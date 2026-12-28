import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/notebook.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import 'passage_picker.dart';

class PassageReview extends StatefulWidget {
  const PassageReview(this.repository, {required this.book, super.key});
  final Notebook repository;
  final String book;
  @override
  State<PassageReview> createState() => _PassageReview();
}

class _PassageReview extends State<PassageReview> {
  late Future<List<Json>> waiting = load();
  bool busy = false;
  Future<List<Json>> load() => widget.repository.placements(widget.book);
  void refresh() => setState(() {
    waiting = load();
  });

  Future<void> settle(Json entry, Json? spot) async {
    if (busy) return;
    final id = (entry['note'] as Json)['id'] as String;
    final words = context.words;
    setState(() => busy = true);
    try {
      await widget.repository.place(id, spot);
      if (!mounted) return;
      toast(
        context,
        spot == null ? words.readerPlaceLeft : words.readerNotePlaced,
      );
      refresh();
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> choose(Json entry) async {
    if (busy) return;
    final note = entry['note'] as Json;
    final spot = await showPage<Json>(
      context,
      PassagePicker(
        widget.repository.api,
        book: widget.book,
        quote: note['quote'] as String? ?? '',
      ),
    );
    if (mounted && spot != null) await settle(entry, spot);
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Subpage.flowing(
      (w) => w.clientReviewPassages,
      (context) => Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 790),
          child: Pending(waiting, (items) {
            if (items.isEmpty) return Notice(w.readerPlaceNoneWaiting);
            return ListView(
              padding:
                  HeadingRoom.inset(context) +
                  EdgeInsets.fromLTRB(
                    18,
                    8,
                    18,
                    MediaQuery.viewPaddingOf(context).bottom + 24,
                  ),
              children: [
                Padding(
                  padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 18, 22),
                  child: text(
                    w.readerPlaceExplain,
                    PhoneType.heading,
                    color: muted,
                  ),
                ),
                for (final item in items)
                  _Waiting(
                    item,
                    key: ValueKey((item['note'] as Json)['id']),
                    busy: busy,
                    use: (spot) => settle(item, spot),
                    choose: () => choose(item),
                  ),
              ],
            );
          }, retry: refresh),
        ),
      ),
    );
  }
}

class _Waiting extends StatelessWidget {
  const _Waiting(
    this.item, {
    required this.busy,
    required this.use,
    required this.choose,
    super.key,
  });
  final Json item;
  final bool busy;
  final ValueChanged<Json?> use;
  final VoidCallback choose;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final note = item['note'] as Json;
    final spot = item['spot'] as Json?;
    final body = notePiece(note['body'] as String? ?? '');
    final chapter = spot?['chapter'];
    final accent = Tones.of(context).accent;
    return PhoneGroup([
      _Passage(w.readerPlaceYourPassage, note['quote'] as String, note: body),
      if (spot != null)
        _Passage(
          chapter == null
              ? w.readerPlaceClosest
              : w.readerPlaceClosestChapter(chapter),
          spot['text'] as String,
        )
      else
        Padding(
          padding: const EdgeInsets.fromLTRB(20, 14, 18, 14),
          child: text(w.readerPlaceNoMatch, PhoneType.heading, color: muted),
        ),
      if (spot != null)
        PhoneRow(
          w.clientUseThisPassage,
          disclosure: false,
          tint: accent,
          onTap: busy ? null : () => use(spot),
        ),
      PhoneRow(
        spot == null ? w.readerPlaceChoose : w.readerPlaceChooseOther,
        tint: spot == null ? accent : null,
        onTap: busy ? null : choose,
      ),
      PhoneRow(
        w.readerPlaceLeave,
        disclosure: false,
        onTap: busy ? null : () => use(null),
      ),
    ]);
  }
}

class _Passage extends StatelessWidget {
  const _Passage(this.label, this.passage, {this.note = ''});
  final String label, passage, note;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(20, 14, 18, 16),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 6,
      children: [
        text(label, PhoneType.detail, color: muted),
        text(
          passage,
          18,
          book: true,
          height: 1.4,
          lines: 12,
          phone: PhoneText.body,
        ),
        if (note.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 6),
            child: text(note, PhoneType.heading, color: muted, lines: 8),
          ),
      ],
    ),
  );
}
