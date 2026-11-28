#!/usr/bin/env python3
"""Sinh app/assets/sources.json (nguồn ROM trên cloud S3/R2) từ file .env.

Dùng:  python tools/gen_sources.py [.env]

Biến trong .env (có thể khai nhiều nguồn: RK_S3_..., RK_S3_2_..., RK_S3_3_...):
  RK_S3_NAME=ROM cloud            # tên hiển thị
  RK_S3_ENDPOINT=https://<account>.r2.cloudflarestorage.com
  R2_ACCOUNT_ID=<account>         # thay cho ENDPOINT nếu dùng Cloudflare R2
  RK_S3_REGION=auto
  RK_S3_BUCKET=roms
  RK_S3_PREFIX=                   # thư mục con trong bucket (tuỳ chọn)
  RK_S3_ACCESS_KEY_ID=...
  RK_S3_SECRET_ACCESS_KEY=...
  RK_S3_PATH_STYLE=true

CẢNH BÁO: khoá nằm trong APK, ai có APK đều đọc được. Chỉ dùng khoá CHỈ-ĐỌC,
giới hạn đúng bucket ROM. File sources.json đã nằm trong .gitignore.
"""
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def load_env(path):
    env = {}
    with open(path, encoding='utf-8-sig') as f:
        for line in f:
            line = line.strip()
            if not line or line.startswith('#') or '=' not in line:
                continue
            k, v = line.split('=', 1)
            v = v.strip()
            if len(v) >= 2 and v[0] == v[-1] and v[0] in '"\'':
                v = v[1:-1]
            env[k.strip()] = v
    return env


def main():
    env_path = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, '.env')
    if not os.path.exists(env_path):
        sys.exit(f'Không thấy {env_path}. Chép .env.example thành .env rồi điền khoá.')
    env = load_env(env_path)
    out = []
    for n in range(1, 10):
        p = 'RK_S3_' if n == 1 else f'RK_S3_{n}_'
        bucket = env.get(p + 'BUCKET')
        if not bucket:
            continue
        endpoint = env.get(p + 'ENDPOINT')
        acct = env.get('R2_ACCOUNT_ID' if n == 1 else f'R2_{n}_ACCOUNT_ID')
        if not endpoint and acct:
            endpoint = f'https://{acct}.r2.cloudflarestorage.com'
        if not endpoint:
            sys.exit(f'{p}ENDPOINT (hoặc R2_ACCOUNT_ID) chưa có')
        for k in ('ACCESS_KEY_ID', 'SECRET_ACCESS_KEY'):
            if not env.get(p + k):
                sys.exit(f'{p}{k} chưa có')
        out.append({
            'kind': 's3',
            'id': f'cloud{n}',
            'name': env.get(p + 'NAME') or ('ROM cloud' if n == 1 else f'ROM cloud {n}'),
            'endpoint': endpoint.rstrip('/'),
            'region': env.get(p + 'REGION', 'auto'),
            'bucket': bucket,
            'prefix': env.get(p + 'PREFIX', ''),
            'accessKeyId': env[p + 'ACCESS_KEY_ID'],
            'secretAccessKey': env[p + 'SECRET_ACCESS_KEY'],
            'pathStyle': env.get(p + 'PATH_STYLE', 'true').lower() != 'false',
        })
    dst = os.path.join(ROOT, 'app', 'assets', 'sources.json')
    with open(dst, 'w', encoding='utf-8') as f:
        json.dump(out, f, indent=2)
    print(f'Đã ghi {len(out)} nguồn vào {dst}')


if __name__ == '__main__':
    main()
