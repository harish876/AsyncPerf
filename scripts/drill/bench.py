#!/usr/bin/env python3
# filepath: /root/WebServerPerf/scripts/drill/bench.py

import subprocess
import re
import os
import json
import argparse
import time
import glob
import yaml  # Add this import for parsing YAML files
from datetime import datetime
from statistics import mean

def run_drill_command(yaml_file, tags="json"):
    """Execute the drill command and return its output"""
    command = f"drill -b {yaml_file} --stats --tags {tags}"
    print(f"Executing: {command}")
    
    try:
        result = subprocess.run(command, shell=True, check=True, 
                               capture_output=True, text=True)
        return result.stdout
    except subprocess.CalledProcessError as e:
        print(f"Error running drill command: {e}")
        print(f"Error output: {e.stderr}")
        return None

def get_config_metadata(yaml_file):
    """Extract metadata from the config file"""
    try:
        with open(yaml_file, 'r') as f:
            config = yaml.safe_load(f)
            
        metadata = {
            'filename': os.path.basename(yaml_file),
            'concurrency': config.get('concurrency', 'unknown')
        }
        
        # Extract other useful fields if available
        for field in ['iterations', 'rampup', 'base']:
            if field in config:
                metadata[field] = config[field]
                
        return metadata
    except Exception as e:
        print(f"Error reading config file {yaml_file}: {e}")
        return {
            'filename': os.path.basename(yaml_file),
            'concurrency': 'unknown'
        }

def parse_benchmark_output(output, config_name, config_metadata, tags):
    """Parse the benchmark output and extract key statistics"""
    if not output:
        return None
        
    results = {
        'config': config_name,
        'metadata': config_metadata,
        'timestamp': datetime.now().isoformat(),
        'summary': {}
    }
    
    # Define only the patterns we want to extract
    patterns = {
        'total_requests': r'Total requests\s+(\d+)',
        'successful_requests': r'Successful requests\s+(\d+)',
        'failed_requests': r'Failed requests\s+(\d+)',
        'requests_per_second': r'Requests per second\s+([\d.]+)',
        'median_time': r'Median time per request\s+(\d+)ms',
        'average_time': r'Average time per request\s+(\d+)ms',
        'percentile_90': r"90.0'th percentile\s+(\d+)ms",
        'percentile_95': r"95.0'th percentile\s+(\d+)ms",
        'percentile_98': r"98.0'th percentile\s+(\d+)ms",
        'percentile_99': r"99.0'th percentile\s+(\d+)ms",
    }
    
    # Identify the endpoint being tested
    endpoint_name = tags
    lines = output.split('\n')
    
    # Add endpoint name to results
    results['endpoint'] = endpoint_name
    
    # Process all lines looking for our metrics
    # For each metric, we'll prioritize the summary section (after "Time taken") if it exists
    summary_values = {}
    endpoint_values = {}
    in_summary = False
    
    for line in lines:
        if 'Time taken for tests' in line:
            in_summary = True
        
        # Clean line to remove endpoint prefix if needed
        clean_line = line
        if not in_summary and endpoint_name and line.strip().startswith(endpoint_name.title()):
            clean_line = re.sub(r'^' + endpoint_name.title() + r'\s+', '', line, flags=re.IGNORECASE)
        
        # Process patterns
        for key, pattern in patterns.items():
            match = re.search(pattern, clean_line, re.IGNORECASE)
            if match:
                value = match.group(1)
                try:
                    # Convert to appropriate type
                    if '.' in value:
                        value = float(value)
                    else:
                        value = int(value)
                    
                    # Store in appropriate dictionary based on section
                    if in_summary:
                        summary_values[key] = value
                    else:
                        endpoint_values[key] = value
                except ValueError:
                    continue
    
    # Combine values, prioritizing summary values when available
    for key in patterns.keys():
        if key in summary_values:
            results['summary'][key] = summary_values[key]
        elif key in endpoint_values:
            results['summary'][key] = endpoint_values[key]
    
    return results

def average_results(result_list):
    """Average the results from multiple runs and store individual values for error bars"""
    if not result_list or len(result_list) == 0:
        return None
        
    # Use the first result as a template
    avg_result = {
        'config': result_list[0]['config'],
        'endpoint': result_list[0]['endpoint'],
        'metadata': result_list[0]['metadata'],  # Include the metadata from the first result
        'timestamp': datetime.now().isoformat(),
        'runs': len(result_list),
        'summary': {}
    }
    
    # Calculate averages and store individual values for each metric in the summary
    metrics = set()
    for result in result_list:
        metrics.update(result['summary'].keys())
    
    for metric in metrics:
        values = [r['summary'].get(metric) for r in result_list if metric in r['summary']]
        if values:
            # Store both average and individual values
            avg_result['summary'][metric] = {
                'average': round(mean(values), 2),
                'values': values  # Store all individual measurements for error bar calculation
            }
    
    return avg_result

def save_to_json(results, filename="benchmark_results.json"):
    """Save benchmark results to a JSON file"""
    if not results:
        return
    
    # Check if file exists to load existing data
    all_results = []
    if os.path.isfile(filename):
        try:
            with open(filename, 'r') as jsonfile:
                all_results = json.load(jsonfile)
                if not isinstance(all_results, list):
                    all_results = [all_results]
        except json.JSONDecodeError:
            all_results = []
    
    # Append new results to the list (either individual results or a list)
    if isinstance(results, list):
        all_results.extend(results)
    else:
        all_results.append(results)
    
    # Write back to file
    with open(filename, 'w') as jsonfile:
        json.dump(all_results, indent=2, sort_keys=True, default=str, fp=jsonfile)
    
    print(f"Results saved to {filename}")

def main():
    parser = argparse.ArgumentParser(description='Run drill benchmarks against multiple configs and average results')
    parser.add_argument('--config-dir', default='./scripts/drill/config', help='Directory containing config files')
    parser.add_argument('--tags', default='json', help='Tags to filter tests')
    parser.add_argument('--output', default='benchmark_results.json', help='Output file')
    parser.add_argument('--runs', type=int, default=5, help='Number of runs per config file')
    parser.add_argument('--delay', type=int, default=2, help='Delay between runs in seconds')
    parser.add_argument('--print', action='store_true', help='Print results to stdout', default=True)
    
    args = parser.parse_args()
    
    # Find all YAML config files in the specified directory
    config_files = glob.glob(os.path.join(args.config_dir, "*.yml"))
    if not config_files:
        print(f"No YAML config files found in {args.config_dir}")
        return
    
    config_files.sort()
    print(f"Found {len(config_files)} config files")
    
    # Results to save at the end
    all_averaged_results = []
    
    # Process each config file
    for config_file in config_files:
        config_name = os.path.basename(config_file).replace('.yml', '')
        print(f"\nProcessing config: {config_name}")
        
        # Extract metadata from the config file
        config_metadata = get_config_metadata(config_file)
        
        # Results for this config
        config_results = []
        
        # Run the benchmark multiple times
        for run in range(args.runs):
            print(f"  Run {run+1}/{args.runs}...")
            output = run_drill_command(config_file, args.tags)
            
            if not output:
                print("  No output received, skipping run")
                continue
            
            # Parse the output
            result = parse_benchmark_output(output, config_name, config_metadata, args.tags)
            if result:
                result['run'] = run + 1
                config_results.append(result)
            
            # Wait between runs (except after the last run)
            if run < args.runs - 1:
                time.sleep(args.delay)
        
        # Calculate average results for this config
        if config_results:
            avg_result = average_results(config_results)
            if avg_result:
                all_averaged_results.append(avg_result)
                print(f"  Averaged results for {config_name}: {avg_result['summary'].get('requests_per_second', 'N/A')} req/sec")
    
    # Save all averaged results
    if all_averaged_results:
        save_to_json(all_averaged_results, args.output)
        
        # Print results if requested
        if args.print:
            print("\nFinal Averaged Results:")
            print(json.dumps(all_averaged_results, indent=2, default=str))
    else:
        print("No results to save")

if __name__ == "__main__":
    main()