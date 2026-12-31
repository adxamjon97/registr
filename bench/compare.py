#!/usr/bin/env python3
"""Compares answers of the bench: compare.py 1c.txt registr.txt [more registr runs]. Exit code 1: something is not equal."""
import sys
from statistics import median


def read(path):
    answers, times = {}, {}
    for line in open(path, encoding='utf-8-sig'):
        parts = line.rstrip('\n').split('|')
        if parts[0] == '=' and len(parts) >= 3:
            answers[parts[1]] = '|'.join(parts[2:])
        elif parts[0] == '~' and len(parts) == 4:
            times[parts[1]] = float(parts[3]) / float(parts[2])
    return answers, times


def split(paths):
    """Files of 1C are named with 1c in front, the others are of Registr."""
    name = lambda path: path.replace('\\', '/').rsplit('/', 1)[-1].lower()
    theirs = [path for path in paths if name(path).startswith('1c')]
    return theirs, [path for path in paths if path not in theirs]


def main(paths):
    theirs, ours = split(paths)
    if not theirs or not ours:
        sys.exit('usage: compare.py 1c-1.txt [1c-2.txt …] registr-1.txt [registr-2.txt …]')
    left, right = [read(path) for path in theirs], [read(path) for path in ours]
    wanted, given = left[0][0], right[0][0]
    different = [key for key in wanted if wanted[key] != given.get(key)]
    print(f'Equal answers: {len(wanted) - len(different)} of {len(wanted)}')
    for key in different:
        print(f'  {key}\n    1C:      {wanted[key]}\n    Registr: {given.get(key, "no answer")}')
    print(f'\n{"Time, ms each":34}{"1C":>10}{"Registr":>10}{"1C / Registr":>14}')
    for key in left[0][1]:
        times = [median(run[1][key] for run in side if key in run[1]) if any(key in run[1] for run in side) else 0 for side in (left, right)]
        ratio = f'{times[0] / times[1]:.1f}' if times[1] else '-'
        print(f'{key:34}{times[0]:10.2f}{times[1]:10.2f}{ratio:>14}')
    return 1 if different else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
