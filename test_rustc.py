import subprocess
import os

with open('test_host.rs', 'w') as f:
    f.write('fn main() { println!("ok"); }\n')

res = subprocess.run(['rustc', 'test_host.rs'], capture_output=True, text=True)
print('Host rustc code:', res.returncode)
if res.stderr:
    print('Host stderr:', res.stderr)

res2 = subprocess.run(['rustc', '--target', 'armv7-linux-androideabi', '--crate-type', 'rlib', 'test_host.rs'], capture_output=True, text=True)
print('armv7 rustc code:', res2.returncode)
if res2.stderr:
    print('armv7 stderr:', res2.stderr)

for f in ['test_host.rs', 'test_host.exe', 'test_host.pdb', 'libtest_host.rlib']:
    if os.path.exists(f):
        os.remove(f)
