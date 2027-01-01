"""The practice program under test: started on a made-up PC with `--test`, told what to do and asked what it shows
by a line of JSON each (the words are in program/src/pipe.rs).
"""
import collections
import json
import queue
import subprocess
import sys
import threading
from pathlib import Path


def beside(name):
    """A file of this folder: with -I Python doesn't look here by itself."""
    if name not in sys.modules:
        import importlib.util
        spec = importlib.util.spec_from_file_location(name, Path(__file__).resolve().parent / f'{name}.py')
        sys.modules[name] = module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
    return sys.modules[name]


screen = beside('screen')


class App:
    def __init__(self, exe, args, env, log):
        self.news, self.over = collections.deque(), False
        self.log = open(log, 'ab')
        self.process = subprocess.Popen([str(exe), *args, '--test'], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=self.log)
        self.answers = queue.Queue()
        threading.Thread(target=self.read, daemon=True).start()

    def read(self):
        for line in self.process.stdout:
            try:
                answer = json.loads(line)
            except ValueError:
                # the program was ended in the middle of a line
                break
            self.news.append(answer)
            if answer.get('re') is not None:
                self.answers.put(answer)
        self.over = True
        self.answers.put(None)

    def write(self, word):
        self.process.stdin.write((json.dumps(word) + '\n').encode())
        self.process.stdin.flush()

    def send(self, word, timeout=20):
        try:
            self.write(word)
            answer = self.answers.get(timeout=timeout)
        except (BrokenPipeError, ValueError, queue.Empty):
            answer = None
        if answer is None:
            raise screen.Broken(f'the program ended or did not answer at {json.dumps(word)}')
        if 'error' in answer:
            raise screen.Broken(f'the program refused {json.dumps(word)}: {answer["error"]}')
        return answer

    def kill(self):
        """As when the power goes."""
        self.process.kill()
        self.process.wait(10)
        self.gone()

    def gone(self):
        """The program has ended: nothing of it is kept."""
        self.log.close()
        try:
            self.process.stdin.close()
        except BrokenPipeError:
            pass
