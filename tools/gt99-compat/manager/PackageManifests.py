"""Optional data-only example for package API tests. Excluded from releases."""
from pathlib import Path
from zipfile import ZipFile, ZipInfo
import sys
out=Path(sys.argv[1])/'Samples'
out.mkdir(parents=True,exist_ok=True)
with ZipFile(out/'SmoothText.gtmod','x') as z:
 z.writestr(ZipInfo('manifest.json'),(Path(__file__).parent/'packages/SmoothText.json').read_bytes())
