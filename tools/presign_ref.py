# Tạo URL ký sẵn bằng botocore (AWS SDK) để đối chiếu test presign của lõi Rust.
import datetime
from unittest import mock
import boto3
from botocore.config import Config
T = datetime.datetime(2026, 11, 27, 10, 20, 30)
class FD(datetime.datetime):
    @classmethod
    def utcnow(cls): return T
    @classmethod
    def now(cls, tz=None): return T.replace(tzinfo=tz) if tz else T
s3 = boto3.client('s3', endpoint_url='https://abc123.r2.cloudflarestorage.com', region_name='auto',
                  aws_access_key_id='AKIDEXAMPLE123', aws_secret_access_key='wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY',
                  config=Config(signature_version='s3v4', s3={'addressing_style': 'path', 'payload_signing_enabled': False}))
with mock.patch('botocore.auth.datetime.datetime', FD):
    print(s3.generate_presigned_url('get_object', Params={'Bucket': 'roms', 'Key': 'roms/snes/Super Mario (USA) [!].sfc'}, ExpiresIn=3600))
