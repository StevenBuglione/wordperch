import 'package:flutter/semantics.dart';
import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:flutter/material.dart';
import 'package:uuid/uuid.dart';
import '../data/notes.dart';
import '../features/notebook/manuscript.dart';
import '../features/notebook/manuscript_view.dart';
import '../kit.dart';
import 'components.dart';

typedef Passage = ({
  String book,
  String href,
  String text,
  int start,
  int end,
  int? chapter,
});

class AnnotationEditor extends StatefulWidget {
  const AnnotationEditor(this.notes, {this.original, this.passage, super.key})
    : assert((original == null) != (passage == null));
  final Annotations notes;
  final Annotation? original;
  final Passage? passage;
  @override
  State<AnnotationEditor> createState() => _AnnotationEditor();
}

class _AnnotationEditor extends State<AnnotationEditor> {
  late final field = TextEditingController(text: widget.original?.body ?? '');
  // A screen reader needs a native multiline editing semantics node. Avoid
  // a second asynchronous writer projecting over the user's live IME state.
  final accessible = SemanticsBinding.instance.semanticsEnabled;
  final history = UndoHistoryController();
  late final manuscript = Manuscript(field);
  late final scroll = af.EditorScrollController(editorState: manuscript.state);
  final id = const Uuid().v4();
  bool saving = false;
  bool get dirty => field.text != (widget.original?.body ?? '');
  @override
  void dispose() {
    history.dispose();
    if (!accessible) {
      scroll.dispose();
      manuscript.dispose();
    }
    field.dispose();
    super.dispose();
  }

  Future<void> save() async {
    if (saving) return;
    setState(() => saving = true);
    final p = widget.passage;
    try {
      final saved = p == null
          ? await widget.notes.edit(widget.original!, field.text)
          : await widget.notes.create(
              p.book,
              href: p.href,
              text: p.text,
              start: p.start,
              end: p.end,
              chapter: p.chapter,
              body: field.text,
              id: id,
            );
      if (!mounted) return;
      if (saved.body != field.text && saved.body != field.text.trim()) {
        toast(
          context,
          'An earlier version was saved. Your current text is still here.',
        );
      } else {
        Navigator.pop(context, true);
      }
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  Future<void> leave() async {
    if (saving) return;
    final discard =
        !dirty ||
        await showDialog<bool>(
              context: context,
              builder: (c) => AlertDialog(
                title: const Text('Discard your changes?'),
                actions: [
                  TextButton(
                    onPressed: () => Navigator.pop(c, false),
                    child: const Text('Keep writing'),
                  ),
                  TextButton(
                    onPressed: () => Navigator.pop(c, true),
                    child: const Text('Discard'),
                  ),
                ],
              ),
            ) ==
            true;
    if (mounted && discard) Navigator.pop(context, false);
  }

  @override
  Widget build(BuildContext context) {
    final p = widget.passage;
    final quote = p == null
        ? widget.original!.quote
        : p.text.substring(p.start, p.end);
    return PopScope<bool>(
      canPop: false,
      onPopInvokedWithResult: (did, _) {
        if (!did) leave();
      },
      child: Scaffold(
        appBar: AppBar(
          leading: IconButton(
            tooltip: 'Close',
            icon: const Icon(Icons.close),
            onPressed: leave,
          ),
          title: Text(p == null ? 'Edit note' : 'New note'),
          actions: [
            IconButton(
              tooltip: 'Undo',
              onPressed: saving
                  ? null
                  : accessible
                  ? history.undo
                  : manuscript.undo,
              icon: const Icon(Icons.undo),
            ),
            TextButton(
              onPressed: saving ? null : save,
              child: Text(saving ? 'Saving…' : 'Save'),
            ),
          ],
        ),
        body: SafeArea(
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 780),
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 24),
                child: accessible
                    ? Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          gap(20),
                          text(
                            '“$quote”',
                            22,
                            book: true,
                            color: muted,
                            lines: 4,
                          ),
                          gap(18),
                          Expanded(
                            child: TextField(
                              undoController: history,
                              controller: field,
                              enabled: !saving,
                              expands: true,
                              maxLines: null,
                              textAlignVertical: TextAlignVertical.top,
                              style: type(19, height: 1.48),
                              decoration: const InputDecoration(
                                labelText: 'Note text',
                                alignLabelWithHint: true,
                              ),
                            ),
                          ),
                        ],
                      )
                    : ManuscriptView(
                        manuscript,
                        displayOf(context),
                        scroll,
                        (_) {},
                        editable: !saving,
                        header: Padding(
                          padding: const EdgeInsets.symmetric(vertical: 22),
                          child: text(
                            '“$quote”',
                            23,
                            book: true,
                            color: muted,
                            lines: 6,
                          ),
                        ),
                      ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
