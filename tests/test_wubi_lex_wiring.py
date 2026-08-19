from __future__ import annotations

import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


class WubiLexWiringTests(unittest.TestCase):
    def test_dict_window_loads_flypy_manager_tab(self) -> None:
        source = (ROOT / "dlg" / "dict" / "dict.aardio").read_text(encoding="utf-8")

        self.assertIn("navFlypy", source)
        self.assertIn('tbs.loadForm(2,"\\dlg\\dict\\flypy.aardio" )', source)
        self.assertIn("winform.showFlypy", source)

    def test_project_file_embeds_flypy_ui_and_project_module(self) -> None:
        project = (ROOT / "default.aproj").read_text(encoding="utf-8")

        self.assertIn('path="dlg\\dict\\flypy.aardio"', project)

    def test_xhyx_project_does_not_use_multi_argument_builder_append(self) -> None:
        source = (ROOT / "lib" / "wubi" / "xhyxProject.aardio").read_text(encoding="utf-8")

        self.assertNotRegex(source, r"\.append\([^\r\n]*,[^\r\n]*,")

    def test_xhyx_project_serializes_real_tabs_and_newlines(self) -> None:
        source = (ROOT / "lib" / "wubi" / "xhyxProject.aardio").read_text(encoding="utf-8")

        self.assertIn("table.category + '\\r\\n'", source)
        self.assertIn("table.alias + '\\r\\n'", source)
        self.assertIn("entry.word + '\\t' + entryCode(entry) + '\\r\\n'", source)

    def test_xhyx_project_normalizes_loaded_shape_and_reports_corrupt_json(self) -> None:
        source = (ROOT / "lib" / "wubi" / "xhyxProject.aardio").read_text(encoding="utf-8")

        self.assertIn("normalizeProject = function(project)", source)
        self.assertIn("normalizeBoolean = function(value", source)
        self.assertIn("小鹤项目文件格式损坏", source)
        self.assertIn("web.json.tryParse", source)

    def test_xhyx_export_avoids_colliding_alias_filenames(self) -> None:
        source = (ROOT / "lib" / "wubi" / "xhyxProject.aardio").read_text(encoding="utf-8")

        self.assertIn("usedPaths", source)
        self.assertIn("while(usedPaths", source)
        self.assertIn(' + " (" + suffix + ").txt"', source)

    def test_flypy_editor_page_has_desktop_style_table_and_editor_controls(self) -> None:
        source = (ROOT / "dlg" / "dict" / "flypy.aardio").read_text(encoding="utf-8")

        self.assertIn('listEntries={cls="vlistview"', source)
        self.assertIn("winform.listEntries.setColumns", source)
        self.assertIn("winform.listEntries.onGetDispItem", source)
        self.assertIn('{"序号";"编码";"词条";"分类";"原行";"固顶";"删除";"来源文件"}', source)
        self.assertIn('"全部码表  (%d)"', source)
        self.assertIn("winform.selectedScopeTableIndex", source)
        self.assertIn("winform.loadRecordIntoEditor", source)
        self.assertIn("winform.applySelectedEntry", source)
        self.assertIn("winform.btnAddEntry.oncommand", source)
        self.assertIn("winform.btnDeleteEntry.oncommand", source)
        self.assertIn("winform.chkFixed.skin(style.checkBox)", source)
        self.assertIn("winform.chkDeleted.skin(style.checkBox)", source)
        self.assertNotIn("winform.applySelectedTable", source)
        self.assertNotIn('text="ymy"', source)
        self.assertIn("DISPLAY_LIMIT = 2000", source)
        self.assertIn("QUERY_DEBOUNCE_MS = 450", source)

    def test_flypy_editor_page_exposes_desktop_style_search_filters(self) -> None:
        source = (ROOT / "dlg" / "dict" / "flypy.aardio").read_text(encoding="utf-8")

        self.assertIn('editCodeFilter={cls="edit"', source)
        self.assertIn('editWordFilter={cls="edit"', source)
        self.assertIn('cmbCategoryFilter={cls="combobox"', source)
        self.assertIn('cmbDuplicateFilter={cls="combobox"', source)
        self.assertIn('chkFuzzy={cls="plus";text="前端模糊"', source)
        self.assertIn('chkFixedOnly={cls="plus";text="仅固顶"', source)
        self.assertIn('chkDeletedOnly={cls="plus";text="仅删除"', source)
        self.assertIn('chkShowAllResults={cls="plus";text="显示全部"', source)
        self.assertIn("DUPLICATE_MODE_BY_LABEL", source)
        self.assertIn("winform.queryOptions = function()", source)
        self.assertIn("winform.duplicateIndexDirty = true", source)
        self.assertIn("winform.ensureDuplicateIndex = function()", source)
        self.assertIn("winform.recordMatchesDuplicateMode = function(entry,duplicateMode)", source)
        self.assertIn("if(options.duplicateMode) winform.ensureDuplicateIndex();", source)
        self.assertNotIn("winform.rebuildDuplicateIndex();\n\tvar scopeTableIndex", source)
        self.assertIn("winform.btnResetQuery.oncommand", source)

    def test_flypy_editor_uses_portable_project_root_and_dirty_state(self) -> None:
        source = (ROOT / "dlg" / "dict" / "flypy.aardio").read_text(encoding="utf-8")
        project_source = (ROOT / "lib" / "wubi" / "xhyxProject.aardio").read_text(encoding="utf-8")

        self.assertNotIn("flypy-table-manager\\local-data\\active", source)
        self.assertIn('winform.editRoot.text = winform.project.root', source)
        self.assertIn("fsys.dlg.openDir", source)
        self.assertIn("winform.projectDirty = false", source)
        self.assertIn("winform.markProjectDirty", source)
        self.assertIn("winform.hasPendingEditorChanges", source)
        self.assertIn("winform.hasUnsavedChanges", source)
        self.assertIn("winform.saveCurrentProject", source)
        self.assertIn("winform.onClose = function", source)
        self.assertIn("project.root", project_source)

    def test_flypy_editor_batches_list_refresh_and_restores_record_identity(self) -> None:
        source = (ROOT / "dlg" / "dict" / "flypy.aardio").read_text(encoding="utf-8")

        self.assertIn("winform.selectedRecordKey", source)
        self.assertIn("winform.recordKey = function(record)", source)
        self.assertIn("winform.findRecordByKey = function(key)", source)
        self.assertIn("winform.listEntries.setRedraw(false)", source)
        self.assertIn("winform.listEntries.setRedraw(true)", source)

    def test_flypy_editor_page_exposes_candidate_order_controls(self) -> None:
        source = (ROOT / "dlg" / "dict" / "flypy.aardio").read_text(encoding="utf-8")

        self.assertIn('btnMakePreferred={cls="plus";text="设为首选"', source)
        self.assertIn('btnMoveEntryUp={cls="plus";text="上移"', source)
        self.assertIn('btnMoveEntryDown={cls="plus";text="下移"', source)
        self.assertIn('btnMoveEntryTop={cls="plus";text="移到顶部"', source)
        self.assertIn("winform.moveSelectedEntry = function(delta)", source)
        self.assertIn("winform.moveSelectedEntryToTop = function()", source)
        self.assertIn("winform.makeSelectedEntryPreferred = function()", source)
        self.assertIn("popmenu.add('设为首选'", source)
        self.assertIn("popmenu.add('上移'", source)
        self.assertIn("popmenu.add('下移'", source)
        self.assertIn("popmenu.add('移到顶部'", source)

    def test_flypy_editor_page_can_import_user_table_separately(self) -> None:
        source = (ROOT / "dlg" / "dict" / "flypy.aardio").read_text(encoding="utf-8")
        project_source = (ROOT / "lib" / "wubi" / "xhyxProject.aardio").read_text(encoding="utf-8")

        self.assertIn('btnImportUser={cls="plus";text="导入用户词库"', source)
        self.assertIn("winform.btnImportUser.oncommand", source)
        self.assertIn("mergeUserTable(winform.project,userTable)", source)
        self.assertIn("mergeUserTable = function(project,userTable)", project_source)
        self.assertIn("candidateKey = function(code)", project_source)

    def test_main_lex_context_menu_can_open_selected_lex_in_flypy_editor(self) -> None:
        lex_source = (ROOT / "dlg" / "dict" / "lex.aardio").read_text(encoding="utf-8")
        dict_source = (ROOT / "dlg" / "dict" / "dict.aardio").read_text(encoding="utf-8")
        flypy_source = (ROOT / "dlg" / "dict" / "flypy.aardio").read_text(encoding="utf-8")

        self.assertIn("'用小鹤编辑器打开'", lex_source)
        self.assertIn("winform.parent.openFlypyEditor(lexName,lexPath)", lex_source)
        self.assertIn("winform.openFlypyEditor = function(lexName,lexPath)", dict_source)
        self.assertIn("frmFlypy.openLexTable(lexName,lexPath)", dict_source)
        self.assertIn("winform.openLexTable = function(lexName,lexPath)", flypy_source)

    def test_flypy_editor_handles_vlistview_selection_signatures(self) -> None:
        source = (ROOT / "dlg" / "dict" / "flypy.aardio").read_text(encoding="utf-8")

        self.assertIn("type(selected) == type.number", source)
        self.assertIn("winform.listEntries.selIndex", source)
        self.assertIn("PREVIEW_LIMIT = 5000", source)
        self.assertIn("limited = true", source)

    def test_flypy_editor_scales_layout_proportionally_on_resize(self) -> None:
        source = (ROOT / "dlg" / "dict" / "flypy.aardio").read_text(encoding="utf-8")

        self.assertIn("winform.layoutScaleNames = {", source)
        self.assertIn("winform.captureLayout = function()", source)
        self.assertIn("winform.layoutPanels = function()", source)
        self.assertIn("winform.layoutTick = function()", source)
        self.assertIn("winform.setInterval(300,winform.layoutTick)", source)
        self.assertIn("winform.onResize = function()", source)
        self.assertIn("winform.captureLayout();", source)
        self.assertIn("layoutDesignW", source)

    def test_main_lex_context_menu_can_copy_selected_local_lex(self) -> None:
        lex_source = (ROOT / "dlg" / "dict" / "lex.aardio").read_text(encoding="utf-8")
        contents_source = (ROOT / "lib" / "app" / "lexContents.aardio").read_text(encoding="utf-8")

        self.assertIn("'复制码表'", lex_source)
        self.assertIn("app.lexContents.copyByIndex(selIndex-1,winform)", lex_source)
        self.assertIn("copyByIndex = function(idx,winform)", contents_source)
        self.assertIn("copy = function(lexName,winform)", contents_source)
        self.assertIn('defaultCopyName = function(lexName)', contents_source)
        self.assertIn('..fsys.copy(sourcePath,lexPath)', contents_source)
        self.assertIn('winform.publish("afterLexListUpdated",true,copyName)', contents_source)
