import os
import sys
import zipfile
import subprocess

sdk = os.environ.get('LOCALAPPDATA', r'C:\Users\sangoku\AppData\Local') + r'\Android\Sdk\build-tools\34.0.0'
zipalign = os.path.join(sdk, 'zipalign.exe')
apksigner = os.path.join(sdk, 'apksigner.bat')
keystore = os.path.expanduser(r'~/.android/debug.keystore')

base_apk = r'C:\GAIA-TV\gaia-native\app\build\outputs\apk\debug\app-debug.apk'
new_so = r'C:\GAIA-TV\gaia-native\app\src\main\jniLibs\armeabi-v7a\libgaia.so'
new_icons = r'C:\GAIA-TV\gaia-native\app\src\main\assets\manga_brush_icons.raw_rgba'
unaligned_apk = r'C:\GAIA-TV\gaia-native\app\build\outputs\apk\debug\temp_unaligned.apk'
final_apk = r'C:\GAIA-TV\gaia-native\app\build\outputs\apk\debug\app-debug-fast.apk'

print('[1/3] Packaging fast APK (updating libgaia.so and assets)...')
with zipfile.ZipFile(base_apk, 'r') as zin, zipfile.ZipFile(unaligned_apk, 'w', compression=zipfile.ZIP_DEFLATED) as zout:
    for item in zin.infolist():
        if item.filename.startswith('META-INF/') or item.filename == 'lib/armeabi-v7a/libgaia.so' or item.filename == 'assets/manga_brush_icons.raw_rgba':
            continue
        zout.writestr(item, zin.read(item.filename))
    
    # Write updated libgaia.so uncompressed so Android can mmap it directly
    zinfo = zipfile.ZipInfo('lib/armeabi-v7a/libgaia.so')
    zinfo.compress_type = zipfile.ZIP_STORED
    with open(new_so, 'rb') as f:
        zout.writestr(zinfo, f.read())

    # Write updated manga_brush_icons.raw_rgba
    if os.path.exists(new_icons):
        zinfo_icons = zipfile.ZipInfo('assets/manga_brush_icons.raw_rgba')
        zinfo_icons.compress_type = zipfile.ZIP_DEFLATED
        with open(new_icons, 'rb') as f:
            zout.writestr(zinfo_icons, f.read())

print('[2/3] Running zipalign (4-byte page aligned for ARMv7/mmap)...')
if os.path.exists(final_apk):
    os.remove(final_apk)
subprocess.check_call([zipalign, '-p', '-f', '4', unaligned_apk, final_apk])
if os.path.exists(unaligned_apk):
    os.remove(unaligned_apk)

print('[3/3] Signing with apksigner (v1 + v2 scheme)...')
java_exe = r'C:\Program Files\Microsoft\jdk-17.0.21.21-hotspot\bin\java.exe'
apksigner_jar = os.path.join(sdk, 'lib', 'apksigner.jar')
subprocess.check_call([java_exe, '-Xmx128M', '-jar', apksigner_jar, 'sign', '--ks', keystore, '--ks-pass', 'pass:android', '--key-pass', 'pass:android', final_apk])

print('=== SUCCESS: Fast APK ready ===')
print('Path:', final_apk)
print('Size:', os.path.getsize(final_apk), 'bytes')
