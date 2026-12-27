import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api/models.g.dart' show AdminAuthor;
import '../../kit.dart';
import '../../ui/leave_page.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../notebook/page/sheet.dart';

Future<AdminAuthor?> showBiographyEditor(
  BuildContext context, {
  required String name,
  required String? saved,
  required String? draft,
  required ValueChanged<String?> keep,
  required Future<AdminAuthor> Function(String text) save,
}) => showNotesSheet<AdminAuthor>(
  context,
  (_) => _BiographyEditor(name, saved, draft, keep, save),
);

class _BiographyEditor extends StatefulWidget {
  const _BiographyEditor(
    this.name,
    this.saved,
    this.draft,
    this.keep,
    this.save,
  );
  final String name;
  final String? saved, draft;
  final ValueChanged<String?> keep;
  final Future<AdminAuthor> Function(String text) save;

  @override
  State<_BiographyEditor> createState() => _BiographyEditorState();
}

class _BiographyEditorState extends State<_BiographyEditor> {
  late final _field = TextEditingController(
    text: widget.draft ?? widget.saved ?? '',
  );
  bool _saving = false;

  String get _text => _field.text.trim();
  bool get _ready => !_saving && _text.isNotEmpty && _text != widget.saved;

  @override
  void dispose() {
    _field.dispose();
    super.dispose();
  }

  void _changed(String _) => setState(
    () => widget.keep(
      _text.isEmpty || _text == widget.saved ? null : _field.text,
    ),
  );

  Future<void> _save() async {
    setState(() => _saving = true);
    try {
      final known = await holdPage(context, () => widget.save(_text));
      if (mounted) leavePage(context, known);
    } on Object catch (error) {
      if (!mounted) return;
      setState(() => _saving = false);
      toast(context, humanError(error));
    }
  }

  @override
  Widget build(BuildContext context) => NotesSheet(
    title: context.words.readerAboutTitle(widget.name),
    done: _ready ? () => unawaited(_save()) : null,
    doneLabel: context.words.commonSave,
    slivers: [
      SliverPadding(
        padding: const EdgeInsets.fromLTRB(UiEdge.page, 6, UiEdge.page, 0),
        sliver: SliverToBoxAdapter(
          child: SheetField(
            _field,
            hint: context.words.libraryBiographyHint,
            changed: _changed,
            first: true,
            most: 4000,
          ),
        ),
      ),
    ],
  );
}
