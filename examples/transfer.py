"""Small, deterministic native example. The learner only sees stdin records."""
import argparse
from pathlib import Path
import subprocess


def table(terms):
    """An integer denotes a set of switches. Combine active sets by parity."""
    return ''.join(str(sum(x & t == t for t in terms) % 2) for x in range(128))


def run(binary, commands):
    result = subprocess.run(
        [binary], input='\n'.join(commands) + '\n', text=True,
        capture_output=True, check=True, timeout=15,
    )
    lines = result.stdout.splitlines()
    if len(lines) != len(commands) or 'error' in lines or result.stderr:
        raise RuntimeError(f'Unexpected Engine response {lines!r} {result.stderr}')
    return lines


def replay(binary):
    # Nine distinct complete lessons per worker. The locations are private to
    # the example generator. Only truth-table rows reach the learner.
    a = ['learn ' + table([64, term]) for term in (3, 5, 6, 9, 10, 12, 17, 18, 20)]
    b = ['learn ' + table([32, term]) for term in (7, 11, 13, 14, 19, 21, 22, 25, 26)]
    packet = run(binary, a + ['export'])[-1]
    if packet != '01070906':
        raise RuntimeError(f'Unexpected donor profile {packet}')

    # A new fixed task. All 29 settings with zero, one or two active switches
    # make the example easy to check by hand. The study samples different rows.
    truth = table([0, 16, 33, 66])
    observed = [x for x in range(128) if x.bit_count() <= 2]
    hidden = [x for x in range(128) if x.bit_count() > 2]
    ask = [f'observe {x} {truth[x]}' for x in observed] + ['predict']
    # The same recipient first runs its own model, then imports, then removes
    # the selection. Reset discards the prior observations before each replay.
    commands = b + ['export'] + ask + ['reset', 'import ' + packet] + ask
    commands += ['reset', 'restore'] + ask + ['export']
    lines = run(binary, commands)
    if lines[len(b)] != '0107090a' or lines[-1] != lines[len(b)]:
        raise RuntimeError('Recipient history changed')
    original, imported, restored = [s for c, s in zip(commands, lines) if c == 'predict']
    donor = run(binary, a + ask)[-1]
    cold = run(binary, ask)[-1]
    if donor != imported or restored != original:
        raise RuntimeError('Transfer or restore changed the expected predictions')

    print(f'Profile {packet}   |   {len(observed)} observed   |   {len(hidden)} hidden')
    print('Run          Correct   Wrong   Withheld')
    for name, answer, expected in [
        ('Original', original, 0), ('Imported', imported, 99), ('Restored', restored, 0),
        ('Donor', donor, 99), ('Cold', cold, 0),
    ]:
        _, labels = answer.split()
        if len(labels) != 128 or set(labels) - set('01?'):
            raise RuntimeError('Malformed prediction')
        correct = sum(labels[x] == truth[x] for x in hidden)
        withheld = sum(labels[x] == '?' for x in hidden)
        wrong = len(hidden) - correct - withheld
        print(f'{name:<10} {correct:>9} {wrong:>7} {withheld:>10}')
        if correct != expected or wrong:
            raise RuntimeError(f'Unexpected {name} result')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path, help='Path to the locally built soul executable')
    replay(parser.parse_args().binary.resolve(strict=True))
