import 'package:material_ui/material_ui.dart';

import '../../data/study.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';

typedef KeptParagraphs = Set<(String, int, String)>;

class ParagraphSave extends StatefulWidget {
  const ParagraphSave(
    this.study,
    this.plan,
    this.index,
    this.format,
    this.label,
    this.kept, {
    super.key,
  });
  final Study study;
  final StudyPlan plan;
  final int index;
  final String format, label;
  final KeptParagraphs kept;
  @override
  State<ParagraphSave> createState() => _ParagraphSaveState();
}

class _ParagraphSaveState extends State<ParagraphSave> {
  bool busy = false;
  (String, int, String) get identity =>
      (widget.plan.operation, widget.index, widget.format);
  Future<void> save() async {
    final key = identity;
    if (busy || widget.kept.contains(key)) return;
    final kept = widget.kept;
    setState(() => busy = true);
    try {
      await widget.study.save(widget.plan, widget.index, widget.format);
      kept.add(key);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    return widget.kept.contains(identity) || busy
        ? Padding(
            padding: const EdgeInsets.all(12),
            child: Semantics(
              liveRegion: true,
              child: text(
                busy ? context.words.commonSaving : context.words.studySaved,
                tv ? 24 : 16,
                color: muted,
                phone: PhoneText.second,
              ),
            ),
          )
        : action(
            widget.label,
            widget.format == 'note' ? Icons.edit_note : Icons.style_outlined,
            save,
            tv: tv,
          );
  }
}
