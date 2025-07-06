import argparse
import json
import os
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.ticker import FuncFormatter
from datetime import datetime
import statistics

def load_benchmark_file(filename):
    """Load a benchmark JSON file"""
    try:
        with open(filename, 'r') as f:
            data = json.load(f)
        return data
    except Exception as e:
        print(f"Error loading benchmark file {filename}: {e}")
        return None

def organize_by_config(data1, data2):
    """Organize benchmark data by config name"""
    result = {}
    
    # Process first file
    for entry in data1:
        config = entry.get('config')
        if config:
            if config not in result:
                result[config] = {'file1': None, 'file2': None}
            result[config]['file1'] = entry
    
    # Process second file
    for entry in data2:
        config = entry.get('config')
        if config:
            if config not in result:
                result[config] = {'file1': None, 'file2': None}
            result[config]['file2'] = entry
    
    return result

def organize_and_average_configs(data1, data2):
    """Organize benchmark data by config name and average duplicate configs"""
    # First, collect all entries by config name
    collected = {}
    
    # Process first file
    for entry in data1:
        config = entry.get('config')
        if config:
            if config not in collected:
                collected[config] = {'file1': [], 'file2': []}
            collected[config]['file1'].append(entry)
    
    # Process second file
    for entry in data2:
        config = entry.get('config')
        if config:
            if config not in collected:
                collected[config] = {'file1': [], 'file2': []}
            collected[config]['file2'].append(entry)
    
    # Now average any duplicates
    result = {}
    for config, entries in collected.items():
        result[config] = {
            'file1': average_duplicate_entries(entries['file1']) if entries['file1'] else None,
            'file2': average_duplicate_entries(entries['file2']) if entries['file2'] else None
        }
    
    return result

def average_duplicate_entries(entries):
    """Average multiple benchmark entries with the same config name"""
    if not entries:
        return None
    
    if len(entries) == 1:
        return entries[0]  # No need to average
    
    # Create a template for the averaged result
    avg_result = {
        'config': entries[0]['config'],
        'metadata': entries[0]['metadata'],  # Keep metadata from first entry
        'endpoint': entries[0].get('endpoint', 'unknown'),
        'timestamp': datetime.now().isoformat(),
        'runs': sum(entry.get('runs', 1) for entry in entries),  # Sum all runs
        'summary': {}
    }
    
    # Collect all metrics that appear in any entry
    all_metrics = set()
    for entry in entries:
        if 'summary' in entry:
            all_metrics.update(entry['summary'].keys())
    
    # Average each metric
    for metric in all_metrics:
        values = []
        for entry in entries:
            if 'summary' in entry and metric in entry['summary']:
                value = entry['summary'][metric]
                if isinstance(value, (int, float)):
                    values.append(value)
        
        if values:
            avg_result['summary'][metric] = round(sum(values) / len(values), 2)
    
    return avg_result

def calculate_percent_diff(val1, val2):
    """Calculate percent difference between two values"""
    if val1 == 0 and val2 == 0:
        return 0
    elif val1 == 0:
        return 100  # Infinite increase from zero
    else:
        return ((val2 - val1) / val1) * 100

def get_config_concurrency(config_data):
    """Get the concurrency value from config metadata"""
    if config_data and 'metadata' in config_data and 'concurrency' in config_data['metadata']:
        return config_data['metadata']['concurrency']
    return 0

def calculate_error_bars(values):
    """Calculate standard error of the mean for error bars"""
    if not values or len(values) <= 1:
        return 0.0
    
    mean_val = sum(values) / len(values)
    variance = sum((x - mean_val) ** 2 for x in values) / (len(values) - 1)
    std_dev = variance ** 0.5
    std_error = std_dev / (len(values) ** 0.5)
    
    return std_error

def get_metric_value_and_error(entry, metric_name):
    """Extract metric value and error bar from entry"""
    if not entry or 'summary' not in entry:
        return 0, 0
    
    metric_data = entry['summary'].get(metric_name)
    if not metric_data:
        return 0, 0
    
    # Handle both old format (single value) and new format (dict with average and values)
    if isinstance(metric_data, dict):
        # New format with individual values
        average = metric_data.get('average', 0)
        values = metric_data.get('values', [])
        error = calculate_error_bars(values)
        return average, error
    else:
        # Old format - single value, no error bar
        return metric_data, 0

def plot_enhanced_bar_comparison(organized_data, metric_name, file1_name, file2_name, output_file=None):
    """Generate an enhanced bar chart comparison for a specific metric"""
    configs = list(organized_data.keys())
    configs.sort()  # Sort configs to ensure consistent order
    
    # Extract metric values, error bars, and concurrency
    metric_values1 = []
    metric_values2 = []
    error_bars1 = []
    error_bars2 = []
    concurrency_values = []
    
    for config in configs:
        entry1 = organized_data[config]['file1']
        entry2 = organized_data[config]['file2']
        
        val1, err1 = get_metric_value_and_error(entry1, metric_name)
        val2, err2 = get_metric_value_and_error(entry2, metric_name)
        
        metric_values1.append(val1)
        metric_values2.append(val2)
        error_bars1.append(err1)
        error_bars2.append(err2)
        
        # Get concurrency value (should be the same for both entries)
        if entry1:
            concurrency = get_config_concurrency(entry1)
        elif entry2:
            concurrency = get_config_concurrency(entry2)
        else:
            concurrency = 0
            
        concurrency_values.append(concurrency)
    
    # Calculate percent differences
    percent_diffs = [calculate_percent_diff(val1, val2) for val1, val2 in zip(metric_values1, metric_values2)]
    
    # Generate x positions
    x = np.arange(len(configs))
    width = 0.35
    
    # Create plot
    fig, ax = plt.subplots(figsize=(14, 8))
    
    # Plot bars with error bars
    bars1 = ax.bar(x - width/2, metric_values1, width, label=file1_name, 
                   yerr=error_bars1, capsize=5, alpha=0.8, color='blue')
    bars2 = ax.bar(x + width/2, metric_values2, width, label=file2_name, 
                   yerr=error_bars2, capsize=5, alpha=0.8, color='orange')
    
    # Add labels, title, legend
    ax.set_xlabel('Configuration (Concurrency)', fontsize=12)
    ax.set_ylabel(metric_name.replace('_', ' ').title(), fontsize=12)
    ax.set_title(f'Comparison of {metric_name.replace("_", " ").title()} by Configuration', fontsize=14)
    
    # Add concurrency to x-tick labels
    config_labels = [f"{config}\n(Conc: {conc})" for config, conc in zip(configs, concurrency_values)]
    ax.set_xticks(x)
    ax.set_xticklabels(config_labels)
    
    ax.legend(fontsize=12)
    
    # Add value labels on bars
    def add_labels(bars, values):
        for bar, value in zip(bars, values):
            height = bar.get_height()
            ax.annotate(f'{value:.2f}',
                       xy=(bar.get_x() + bar.get_width() / 2, height),
                       xytext=(0, 3),  # 3 points vertical offset
                       textcoords="offset points",
                       ha='center', va='bottom',
                       fontsize=10)
    
    add_labels(bars1, metric_values1)
    add_labels(bars2, metric_values2)
    
    # Add percent difference labels
    for i, (diff, val1, val2) in enumerate(zip(percent_diffs, metric_values1, metric_values2)):
        if val1 > 0 and val2 > 0:  # Only add if both values exist
            y_pos = max(val1, val2) + max(val1, val2) * 0.05  # Position above the higher bar
            color = 'green' if diff >= 0 else 'red'
            marker = '▲' if diff >= 0 else '▼'
            ax.annotate(f'{marker} {abs(diff):.1f}%',
                       xy=(x[i], y_pos),
                       ha='center', va='bottom',
                       color=color, 
                       fontweight='bold',
                       fontsize=11)
    
    # Add grid for better readability
    ax.grid(axis='y', linestyle='--', alpha=0.7)
    
    # Adjust layout
    plt.tight_layout()
    
    # Save or show the plot
    if output_file:
        plt.savefig(output_file)
        print(f"Plot saved to {output_file}")
    else:
        plt.show()

def plot_all_metrics_combined(organized_data, metrics, file1_name, file2_name, output_file=None):
    """Generate a single chart showing multiple metrics side by side"""
    configs = list(organized_data.keys())
    configs.sort()  # Sort configs to ensure consistent order
    
    # Create plot with subplots - one row per config
    fig, axes = plt.subplots(len(configs), 1, figsize=(16, 5 * len(configs)))
    if len(configs) == 1:
        axes = [axes]  # Make it iterable for single config case
    
    for idx, config in enumerate(configs):
        ax = axes[idx]
        entry1 = organized_data[config]['file1']
        entry2 = organized_data[config]['file2']
        concurrency = get_config_concurrency(entry1 or entry2)
        
        # Get values for all metrics
        metrics_values1 = []
        metrics_values2 = []
        error_bars1 = []
        error_bars2 = []
        percent_diffs = []
        
        for metric in metrics:
            val1, err1 = get_metric_value_and_error(entry1, metric)
            val2, err2 = get_metric_value_and_error(entry2, metric)
            metrics_values1.append(val1)
            metrics_values2.append(val2)
            error_bars1.append(err1)
            error_bars2.append(err2)
            percent_diffs.append(calculate_percent_diff(val1, val2))
        
        # Generate x positions
        x = np.arange(len(metrics))
        width = 0.35
        
        # Plot bars with error bars
        bars1 = ax.bar(x - width/2, metrics_values1, width, label=file1_name,
                       yerr=error_bars1, capsize=5, alpha=0.8, color='blue')
        bars2 = ax.bar(x + width/2, metrics_values2, width, label=file2_name,
                       yerr=error_bars2, capsize=5, alpha=0.8, color='orange')
        
        # Set title for this subplot
        ax.set_title(f'{config} (Concurrency: {concurrency})', fontsize=14)
        
        # Clean up metric names for display
        metric_labels = [m.replace('_', ' ').title() for m in metrics]
        ax.set_xticks(x)
        ax.set_xticklabels(metric_labels, rotation=45, ha='right')
        
        # Add value labels
        def add_labels(bars, values):
            for bar, value in zip(bars, values):
                height = bar.get_height()
                ax.annotate(f'{value:.2f}',
                           xy=(bar.get_x() + bar.get_width() / 2, height),
                           xytext=(0, 3),
                           textcoords="offset points",
                           ha='center', va='bottom',
                           fontsize=10)
        
        add_labels(bars1, metrics_values1)
        add_labels(bars2, metrics_values2)
        
        # Add percent difference labels
        for i, (diff, val1, val2) in enumerate(zip(percent_diffs, metrics_values1, metrics_values2)):
            if val1 > 0 and val2 > 0:
                y_pos = max(val1, val2) + max(val1, val2) * 0.05
                color = 'green' if diff >= 0 else 'red'
                marker = '▲' if diff >= 0 else '▼'
                ax.annotate(f'{marker} {abs(diff):.1f}%',
                           xy=(x[i], y_pos),
                           ha='center', va='bottom',
                           color=color, 
                           fontweight='bold',
                           fontsize=11)
        
        # Add legend and grid
        ax.legend()
        ax.grid(axis='y', linestyle='--', alpha=0.7)
    
    # Adjust layout
    plt.tight_layout()
    
    # Save or show the plot
    if output_file:
        plt.savefig(output_file)
        print(f"Plot saved to {output_file}")
    else:
        plt.show()

def plot_metrics_as_subplots(organized_data, metrics, file1_name, file2_name, output_file=None):
    """Generate a single figure with 4 subplots, one for each metric"""
    if len(metrics) > 4:
        print(f"Warning: Only the first 4 metrics will be shown in the subplots")
        metrics = metrics[:4]
    elif len(metrics) < 4:
        print(f"Warning: Received only {len(metrics)} metrics, some subplots will be empty")
    
    configs = list(organized_data.keys())
    configs.sort()  # Sort configs to ensure consistent order
    
    # Create figure with 2x2 subplots
    fig, axes = plt.subplots(2, 2, figsize=(18, 14))
    axes = axes.flatten()  # Flatten to make indexing easier
    
    # Common styling
    width = 0.35
    x = np.arange(len(configs))
    
    # Keep track of all bars for legend
    all_bars1 = []
    all_bars2 = []
    
    # Process each metric in a separate subplot
    for idx, metric in enumerate(metrics[:4]):  # Limit to first 4 metrics
        ax = axes[idx]
        
        # Extract metric values, error bars, and concurrency
        metric_values1 = []
        metric_values2 = []
        error_bars1 = []
        error_bars2 = []
        concurrency_values = []
        
        for config in configs:
            entry1 = organized_data[config]['file1']
            entry2 = organized_data[config]['file2']
            
            val1, err1 = get_metric_value_and_error(entry1, metric)
            val2, err2 = get_metric_value_and_error(entry2, metric)
            
            metric_values1.append(val1)
            metric_values2.append(val2)
            error_bars1.append(err1)
            error_bars2.append(err2)
            
            # Get concurrency value (should be the same for both entries)
            if entry1:
                concurrency = get_config_concurrency(entry1)
            elif entry2:
                concurrency = get_config_concurrency(entry2)
            else:
                concurrency = 0
                
            concurrency_values.append(concurrency)
        
        # Calculate percent differences
        percent_diffs = [calculate_percent_diff(val1, val2) for val1, val2 in zip(metric_values1, metric_values2)]
        
        # Plot bars with error bars
        bars1 = ax.bar(x - width/2, metric_values1, width, color='#1f77b4', alpha=0.8,
                       yerr=error_bars1, capsize=5)  # Blue
        bars2 = ax.bar(x + width/2, metric_values2, width, color='#ff7f0e', alpha=0.8,
                       yerr=error_bars2, capsize=5)  # Orange
        
        if idx == 0:  # Only save bars from first plot for legend
            all_bars1 = bars1
            all_bars2 = bars2
        
        # Add title and labels
        metric_title = metric.replace('_', ' ').title()
        ax.set_title(f'{metric_title}', fontsize=14)
        ax.set_xlabel('Configuration', fontsize=11)
        ax.set_ylabel(metric_title, fontsize=12)
        
        # Add concurrency to x-tick labels
        config_labels = [f"{config}\n(Conc: {conc})" for config, conc in zip(configs, concurrency_values)]
        ax.set_xticks(x)
        ax.set_xticklabels(config_labels)
        
        # Add value labels on bars
        def add_labels(bars, values):
            for bar, value in zip(bars, values):
                height = bar.get_height()
                ax.annotate(f'{value:.2f}',
                           xy=(bar.get_x() + bar.get_width() / 2, height),
                           xytext=(0, 3),
                           textcoords="offset points",
                           ha='center', va='bottom',
                           fontsize=9)
        
        add_labels(bars1, metric_values1)
        add_labels(bars2, metric_values2)
        
        # Add percent difference labels
        for i, (diff, val1, val2) in enumerate(zip(percent_diffs, metric_values1, metric_values2)):
            if val1 > 0 and val2 > 0:  # Only add if both values exist
                y_pos = max(val1, val2) + max(val1, val2) * 0.05
                color = 'green' if diff >= 0 else 'red'
                marker = '▲' if diff >= 0 else '▼'
                ax.annotate(f'{marker} {abs(diff):.1f}%',
                           xy=(x[i], y_pos),
                           ha='center', va='bottom',
                           color=color, 
                           fontweight='bold',
                           fontsize=10)
        
        # Add grid for better readability
        ax.grid(axis='y', linestyle='--', alpha=0.7)
    
    # Add a single legend at the figure level
    fig.legend([all_bars1[0], all_bars2[0]], 
               [file1_name, file2_name], 
               loc='upper center', 
               bbox_to_anchor=(0.5, 0.98),
               ncol=2, 
               fontsize=12)
    
    # Add overall title
    fig.suptitle('Performance Metrics Comparison', fontsize=16, y=1.0)
    
    # Adjust layout
    plt.tight_layout(rect=[0, 0, 1, 0.95])  # Make room for the figure legend
    
    # Save or show the plot
    if output_file:
        plt.savefig(output_file)
        print(f"Plot saved to {output_file}")
    else:
        plt.show()

def main():
    parser = argparse.ArgumentParser(description='Compare two benchmark JSON files and generate bar chart plots')
    parser.add_argument('file1', help='First benchmark JSON file')
    parser.add_argument('file2', help='Second benchmark JSON file')
    parser.add_argument('--metrics', nargs='+', 
                        default=['requests_per_second', 'percentile_90', 'percentile_95', 'percentile_98'],
                        help='Metrics to compare')
    parser.add_argument('--output-dir', default='.', help='Directory to save output plots')
    parser.add_argument('--file1-name', help='Label for file1 in plots')
    parser.add_argument('--file2-name', help='Label for file2 in plots')
    parser.add_argument('--combined', action='store_true', help='Generate a combined metrics chart')
    parser.add_argument('--individual', action='store_true', help='Generate individual metric charts')
    parser.add_argument('--all-in-one', action='store_true', default=True, 
                        help='Generate 4 metrics as subplots in one chart')
    
    args = parser.parse_args()
    
    # Load benchmark files
    data1 = load_benchmark_file(args.file1)
    data2 = load_benchmark_file(args.file2)
    
    if not data1 or not data2:
        print("Failed to load benchmark files")
        return
    
    # Set file names for legends
    file1_name = args.file1_name if args.file1_name else os.path.basename(args.file1).replace('_json_results.json', '')
    file2_name = args.file2_name if args.file2_name else os.path.basename(args.file2).replace('_json_results.json', '')
    
    # Organize data by config
    organized_data = organize_and_average_configs(data1, data2)
    
    # Create output directory if it doesn't exist
    os.makedirs(args.output_dir, exist_ok=True)
    
    # Generate all 4 metrics in a single 2x2 subplot chart
    if args.all_in_one:
        output_file = os.path.join(args.output_dir, 'all_metrics_comparison.png')
        plot_metrics_as_subplots(organized_data, args.metrics, file1_name, file2_name, output_file)
    
    # Generate individual bar chart for each requested metric if requested
    if args.individual:
        for metric in args.metrics:
            output_file = os.path.join(args.output_dir, f'{metric}_comparison.png')
            plot_enhanced_bar_comparison(organized_data, metric, file1_name, file2_name, output_file)
    
    # Generate combined metrics chart if requested
    if args.combined:
        output_file = os.path.join(args.output_dir, 'combined_metrics.png')
        plot_all_metrics_combined(organized_data, args.metrics, file1_name, file2_name, output_file)

if __name__ == "__main__":
    main()