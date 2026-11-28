#!/usr/bin/env python3
"""Chép một phần ROM vào app/assets/roms/ để đóng gói sẵn trong APK.

Dùng:  python tools/bundle_roms.py <thư mục roms> [--systems nes,snes] [--max-mb 300] [--list ds.txt]

- Giữ nguyên cấu trúc thư mục con (nes/, snes/, arcade/...) để app nhận đúng máy.
- --list: file mỗi dòng một tên file (vd. dino.zip) để chỉ chép đúng các game đó.
- Bỏ qua file khi tổng dung lượng vượt --max-mb (APK quá lớn sẽ chậm cài; ROM còn
  lại nên để trên USB hoặc R2).
- Tự cập nhật danh sách thư mục ROM trong app/pubspec.yaml (Flutter không tự lấy
  thư mục con).
- Muốn build không kèm ROM: xoá các thư mục con trong app/assets/roms/ (giữ .keep)
  rồi chạy lại script với --max-mb 0 để làm sạch pubspec.yaml.
"""
import argparse
import os
import shutil

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DST = os.path.join(ROOT, 'app', 'assets', 'roms')
SKIP = {'.txt', '.nfo', '.jpg', '.png', '.xml', '.dat', '.srm', '.state', '.cfg'}


def update_pubspec():
    dirs = ['assets/roms/']
    for dirpath, subdirs, _ in os.walk(DST):
        subdirs.sort()
        for d in subdirs:
            rel = os.path.relpath(os.path.join(dirpath, d), os.path.join(ROOT, 'app'))
            dirs.append(rel.replace(os.sep, '/') + '/')
    p = os.path.join(ROOT, 'app', 'pubspec.yaml')
    with open(p, encoding='utf-8') as f:
        s = f.read()
    a = s.index('    # roms-begin')
    a = s.index('\n', a) + 1
    b = s.index('    # roms-end')
    s = s[:a] + ''.join(f'    - {d}\n' for d in dirs) + s[b:]
    with open(p, 'w', encoding='utf-8') as f:
        f.write(s)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('src')
    ap.add_argument('--systems', default='')
    ap.add_argument('--max-mb', type=int, default=300)
    ap.add_argument('--list', default='')
    a = ap.parse_args()
    systems = {s.strip().lower() for s in a.systems.split(',') if s.strip()}
    wanted = None
    if a.list:
        with open(a.list, encoding='utf-8') as f:
            wanted = {l.strip().lower() for l in f if l.strip()}
    budget = a.max_mb * 1024 * 1024
    total = n = skipped = 0
    for dirpath, subdirs, files in os.walk(a.src):
        subdirs.sort()
        rel = os.path.relpath(dirpath, a.src)
        top = rel.split(os.sep)[0].lower()
        if systems and top not in systems:
            continue
        for fn in sorted(files):
            if os.path.splitext(fn)[1].lower() in SKIP:
                continue
            if wanted is not None and fn.lower() not in wanted:
                continue
            src = os.path.join(dirpath, fn)
            size = os.path.getsize(src)
            if total + size > budget:
                skipped += 1
                continue
            dst = os.path.join(DST, rel, fn)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.copy2(src, dst)
            total += size
            n += 1
    update_pubspec()
    print(f'Đã chép {n} file, {total / 1048576:.1f} MB vào {DST}')
    if skipped:
        print(f'Bỏ qua {skipped} file vì vượt --max-mb {a.max_mb}')


if __name__ == '__main__':
    main()
