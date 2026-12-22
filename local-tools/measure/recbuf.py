# recbuf.py <record folder> [hash] [frame]: lists the buffers in a pass record made with LARP_RECORD_BUFFERS_KB: every run
# of a watched shader, and for each view it read or wrote its place (stage, table, entry), address, size and how much of
# it was kept, `in` as it was before the run and `out` after it. To work with the numbers use it as a module:
#   r = recbuf.Record(folder); run = r.runs[0]; r.data(run, 'compute t1+8 uav-buffer out').view('<u4')
import os, re, sys, numpy as np
RUN = re.compile(r'exec (\d+) frame (\d+) .*?program (\S+) what (.*)')
VIEW = re.compile(r'\s+constants place (.+?) address (0x[0-9a-f]+) bytes (\d+) view (\d+) bind .+? submission .+? card (.+)$')
class Record:
    def __init__(self, folder):
        self.folder = folder; self.packs = {}; self.runs = []; self.open = {}
        for l in open(os.path.join(folder, 'packs.txt')):
            p = l.split()
            if len(p) >= 4: self.packs[p[0]] = (p[1], int(p[2]), int(p[3]))  # (name: its file, where in it, bytes)
        run = None
        for l in open(os.path.join(folder, 'index.txt'), errors='replace'):
            if l.startswith('exec '):
                m = RUN.match(l); run = dict(id=int(m[1]), frame=int(m[2]), program=m[3].split(':')[-1], what=m[4].strip(), views={}) if m else None
                if run: self.runs.append(run)
            elif run and (m := VIEW.match(l)): run['views'][m[1]] = dict(address=int(m[2], 16), kept=int(m[3]), size=int(m[4]), name=m[5].strip())
    def data(self, run, place):
        v = run['views'].get(place)
        if not v or v['name'] not in self.packs: return None
        file, at, n = self.packs[v['name']]
        if file not in self.open: self.open[file] = open(os.path.join(self.folder, file), 'rb')
        self.open[file].seek(at); return np.frombuffer(self.open[file].read(min(n, v['kept'])), np.uint8)
if __name__ == '__main__':
    if len(sys.argv) < 2: sys.exit('recbuf.py <record folder> [hash] [frame]')
    want = sys.argv[2].lower() if len(sys.argv) > 2 else ''; frame = int(sys.argv[3]) if len(sys.argv) > 3 else None
    for run in Record(sys.argv[1]).runs:
        if not run['program'].startswith(want) or not run['views'] or frame not in (None, run['frame']): continue
        print('frame %d run %d %s %s' % (run['frame'], run['id'], run['program'], run['what'][:60]))
        for place, v in run['views'].items(): print('    %-34s %#14x %10d bytes, %d kept' % (place, v['address'], v['size'], v['kept']))
