# firstlane.py <folder from rtlist.py> [-v]: looks for the bug that made glass reflections flicker in blocks.
#
# While a ray looks for its hit, the shader's see-through test looks up the texture of each thing it meets (the `body` of
# a site in source/crates/larp-shader/src/emit/sites/table). The console compiler reads the place of that texture's
# coordinates from the first ray of the group (v_readfirstlane_b32). On PC the rays of a group can each be at a different
# mesh there, and all but the first then use the wrong mesh's. Such a read has to be listed in the entry's `own_lanes`.
#
# For every such read that opens no loop over the rays' values, this follows the value back through the test to what it
# was made from, by the entry's own list of what each load is:
#   listed      in own_lanes, each ray uses its own
#   per object  only from the object's own fields, in a test that runs once per object: the same for all rays, fine
#   NOT LISTED  anything else: rays can get another mesh's value
# -v prints each read. It goes by the listing's order and not by its branches, so read the shader before trusting it.
import glob, os, re, sys
if len(sys.argv) < 2: sys.exit('firstlane.py <folder from rtlist.py> [-v]')
TABLE = os.environ.get('TABLE') or os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../source/crates/larp-shader/src/emit/sites/table')
OBJECT = {'InstanceId', 'Contribution', 'Base', 'InstanceIndex'}  # (Field: the same wherever a ray hits the object)
hexes = lambda pattern, t: [int(x, 16) for x in re.findall(pattern, t, re.M)]

def regs(text):
    """The registers an operand names: {'v12', 's8', ...}."""
    found = {a + str(n) for a, n in re.findall(r'\b([sv])(\d+)\b', text)}
    for a, lo, hi in re.findall(r'\b([sv])\[(\d+):(\d+)\]', text): found |= {a + str(n) for n in range(int(lo), int(hi) + 1)}
    return found | set(re.findall(r'\bvcc(?=_lo|_hi|\b)', text))

def parse(path):
    """[(offset, name, operands, written, read)]"""
    rows = []
    for l in open(path, encoding='utf-8', errors='replace'):
        m = re.match(r'\s+([0-9a-f]{6}): (?:[0-9A-F]{8} ?)+\s+(\S+)\s*(.*)$', l.rstrip('\n'))
        if not m: continue
        name, ops = m.group(2), m.group(3); first, _, rest = ops.partition(',')
        if name.startswith(('s_cbranch', 's_branch', 's_cmp', 's_waitcnt', 'exp')) or '_store' in name: first, rest = '', ops
        elif re.match(r'v_(add|sub|subrev)_co|v_mad_u64|v_div_scale', name):  # (the carry out is written too)
            second, _, rest = rest.partition(','); first += ',' + second
        if name.startswith(('v_fmac', 'v_mac', 's_mulk', 's_addk')): rest += ',' + first
        rows.append((int(m.group(1), 16), name, ops, regs(first), regs(rest)))
    return rows

def origin(rows, start, at, value, loads):
    """What `value`, read by row `at`, was made from inside the test that begins at row `start`."""
    found = set(); todo = [(at, r) for r in value]; done = set()
    while todo:
        i, r = todo.pop()
        if (i, r) in done: continue
        done.add((i, r)); q = i - 1
        while q >= start and r not in rows[q][3]: q -= 1
        if q < start:
            if r[0] == 'v': found.add('a value from before the test')
        elif rows[q][0] in loads: found.add(loads[rows[q][0]])
        else: todo += [(q, x) for x in rows[q][4]]
    return found

listings = {os.path.basename(p)[:-4]: parse(p) for p in glob.glob(os.path.join(sys.argv[1], '*.dis'))}
if not listings: sys.exit('no .dis files in ' + sys.argv[1])
walks = {n: {r[0] for r in rows if 'image_bvh' in r[1]} for n, rows in listings.items()}
bad = unknown = 0
for path in sorted(glob.glob(os.path.join(TABLE, '*.rs'))):
    text = re.sub(r'//.*', '', open(path, encoding='utf-8').read()); name = os.path.basename(path)[:-3]
    tests = set(hexes(r'^\s*test: (0x[0-9a-f]+)', text) + hexes(r'bottom: Some\((0x[0-9a-f]+)\)', text))
    # The listing whose ray walks are at the entry's places (variants of one shader can be the same code).
    match = sorted((n for n in listings if tests <= walks[n]), key=lambda n: (len(walks[n]) - len(tests), n))
    if not match: print('%s  no listing fits' % name); unknown += 1; continue
    rows = listings[match[0]]; own = set(hexes(r'(0x[0-9a-f]+)', re.search(r'own_lanes: &\[(.*?)\]', text, re.S).group(1)))
    count = {'listed': 0, 'per object': 0, 'NOT LISTED': 0}; lines = []
    for body in re.findall(r'body: Some\(Body \{(.*?)\n\s*\}\)', text, re.S):
        c, j = hexes(r'\bc: (0x[0-9a-f]+)', body)[0], hexes(r'\bj: (0x[0-9a-f]+)', body)[0]
        loads = {int(a, 16): f for a, f in re.findall(r'\((0x[0-9a-f]+), Field::(\w+)', body)}
        once = 'Meaning::Instance' in body.split('scalars:')[-1]
        span = [i for i, r in enumerate(rows) if c <= r[0] < j]
        for i in span:
            at, op, ops, to, value = rows[i]
            if op != 'v_readfirstlane_b32': continue
            # (a loop over the rays' values: the value read is compared with each ray's own right after)
            if any(r[1].startswith('v_cmp') and '_eq_' in r[1] and (to | value) <= regs(r[2]) or r[1].startswith('v_cmp') and '_eq_u64' in r[1] and to & regs(r[2]) for r in rows[i + 1:i + 12]): continue
            made = origin(rows, span[0], i, value, loads)
            kind = 'listed' if at in own else 'per object' if once and made and made <= OBJECT else 'NOT LISTED'
            count[kind] += 1; lines.append('    %#x  %-10s  %s' % (at, kind, 'from ' + ', '.join(sorted(made)) if made else 'from constants'))
    bad += count['NOT LISTED'] > 0
    print('%s  %-100s listed %2d, per object %2d%s' % (name, match[0], count['listed'], count['per object'], ', NOT LISTED %d' % count['NOT LISTED'] if count['NOT LISTED'] else ''))
    if '-v' in sys.argv: print('\n'.join(lines))
print('%d shaders with reads that should be listed%s' % (bad, ', %d with no listing' % unknown if unknown else ''))
