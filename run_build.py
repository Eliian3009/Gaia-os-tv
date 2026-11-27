import subprocess
import sys
import os

os.chdir(r'C:\GAIA-TV\gaia-native')
cmd = ['cargo', 'ndk', '-t', 'armeabi-v7a', '-P', '26', '-o', r'app\src\main\jniLibs', 'build', '--release', '--lib', '-j', '1']
print('Executing:', ' '.join(cmd))
sys.stdout.flush()

p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, bufsize=1)
with open('build.log', 'w', encoding='utf-8') as f:
    for line in p.stdout:
        f.write(line)
        f.flush()
        print(line, end='')
        sys.stdout.flush()

rc = p.wait()
print(f'Finished with return code: {rc}')
sys.exit(rc)
