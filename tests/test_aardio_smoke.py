from __future__ import annotations

import subprocess
import textwrap
import unittest
import os
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
AARDIO_EXE = Path(r"I:\AI\Vibe Coding\tools\aardio\aardio.exe")


@unittest.skipUnless(
    AARDIO_EXE.exists() and os.environ.get("AARDIO_HEADLESS_SMOKE") == "1",
    "aardio.exe opens the IDE here; set AARDIO_HEADLESS_SMOKE=1 only with a real headless runner",
)
class AardioSmokeTests(unittest.TestCase):
    def test_xhyx_project_module_imports_in_aardio(self) -> None:
        smoke_path = ROOT / ".tmp_xhyx_import_smoke.aardio"
        smoke_path.write_text(
            textwrap.dedent(
                """\
                import wubi.xhyxProject;

                var flypyTable,err = wubi.xhyxProject.parseTableText(
                    "---config@码表分类=主码\\r\\n"
                    + "---config@码表别名=首选字词\\r\\n"
                    + "有没有\\tymyz\\r\\n"
                    + "一模一样\\tymyy#固\\r\\n"
                );

                if(!flypyTable){
                    error(err,2);
                }

                var project = wubi.xhyxProject.newProject();
                flypyTable.order = 1;
                table.push(project.tables,flypyTable);

                var text = wubi.xhyxProject.toWubiText(project);
                if(!string.indexOf(text,"ymy\\t有没有")){
                    error("missing ymy anchor",2);
                }

                var flypyForm,loadErr = loadcode("/dlg/dict/flypy.aardio");
                if(!flypyForm){
                    error(loadErr,2);
                }

                var frm = flypyForm();
                if(!frm){
                    error("flypy form failed",2);
                }

                frm.close();
                """
            ),
            encoding="utf-8",
        )
        try:
            subprocess.run(
                [str(AARDIO_EXE), str(smoke_path)],
                cwd=ROOT,
                check=True,
                timeout=15,
            )
        finally:
            smoke_path.unlink(missing_ok=True)
