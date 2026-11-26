import subprocess, sys, time, re
# Run ngspice on deck.cir in cwd; write "wall_s sim_time" for each progress mark to progress.txt.
t0 = time.time()
p = subprocess.Popen(['ngspice', '-b', 'deck.cir'], stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
out = open('progress.txt', 'w'); log = open('run.log', 'wb'); buf = b''
while True:
    chunk = p.stdout.read1(4096)
    if not chunk: break
    log.write(chunk); log.flush(); buf += chunk
    for m in re.findall(rb'Reference value :\s+([0-9.eE+-]+)', buf):
        out.write(f'{time.time()-t0:.1f} {float(m):.5e}\n'); out.flush()
    buf = buf[-64:] if b'Reference value' not in buf[-64:] else buf[-64:]
    buf = b'' if re.search(rb'Reference value :\s+[0-9.eE+-]+\s', buf) else buf
out.write(f'done {time.time()-t0:.1f} rc {p.wait()}\n')
