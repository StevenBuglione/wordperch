import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/study_page.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../chapter_name.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'evidence_people.dart';
import 'layout.dart';
import 'phone_page.dart';
import 'place.dart';

const _categories = {
  'Timeline',
  'Contrast',
  'Characters',
  'Connections',
  'Highlights',
};

String _categoryLabel(ReaderStrings w, String kind) => switch (kind) {
  'Timeline' => w.studyEvidenceTimeline,
  'Contrast' => w.studyEvidenceContrast,
  'Characters' => w.studyEvidencePeople,
  'Connections' => w.studyEvidenceTogether,
  'Highlights' => w.studyEvidenceHighlights,
  _ => w.studyPassage,
};

final _part = RegExp(r'[\p{L}\p{N}]', unicode: true);
Iterable<Match> _mentions(String quote, String name) sync* {
  if (name.trim().isEmpty) return;
  for (final m in name.allMatches(quote)) {
    if ((m.start == 0 || !_part.hasMatch(quote[m.start - 1])) &&
        (m.end == quote.length || !_part.hasMatch(quote[m.end]))) {
      yield m;
    }
  }
}

class EvidenceIndex {
  EvidenceIndex(StudyPage page) {
    for (final b in page.blocks) {
      final k = b['kind'] as String;
      if (!_categories.contains(k) || groups.containsKey(k)) continue;
      final sources =
          (b['sources'] as List)
              .cast<int>()
              .where((i) => i >= 0 && i < page.sources.length)
              .toSet()
              .toList()
            ..sort();
      if (sources.isNotEmpty) groups[k] = sources;
    }
    for (final i in groups['Characters'] ?? const <int>[]) {
      final source = page.sources[i];
      for (final n
          in (source['names'] as List? ?? const []).cast<String>().toSet()) {
        if (_mentions(source['quote'] as String, n).isNotEmpty) {
          (people[n] ??= []).add(i);
        }
      }
    }
    if (people.isEmpty) groups.remove('Characters');
  }
  final groups = <String, List<int>>{}, people = <String, List<int>>{};
}

class Evidence extends StatefulWidget {
  const Evidence(
    this.page,
    this.source,
    this.read,
    this.place, {
    this.shownQuote,
    super.key,
  });
  final String? shownQuote;
  final StudyPage page;
  final StudyPlace place;
  final Json source;
  final ValueChanged<Json> read;
  @override
  State<Evidence> createState() => EvidenceState();
}

class EvidenceState extends State<Evidence> {
  late final index = EvidenceIndex(widget.page);
  final readButton = FocusNode(debugLabel: 'Study passage');
  Size? viewport;

  @override
  void dispose() {
    readButton.dispose();
    super.dispose();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final size = MediaQuery.sizeOf(context);
    if (viewport != size && group != 'source') unawaited(reveal());
    viewport = size;
  }

  int _revision = 0;

  Future<void> reveal() async {
    final revision = ++_revision;
    await WidgetsBinding.instance.endOfFrame;
    if (!mounted || group == 'source' || revision != _revision) return;
    if (widget.place.returnToEvidence) {
      widget.place.returnToEvidence = false;
      readButton.requestFocus();
    }
    final target = readButton.context;
    if (target != null && target.mounted) {
      await Scrollable.ensureVisible(
        target,
        alignment: .86,
        duration: motion(context, 180),
      );
    }
  }

  void select(VoidCallback change) {
    setState(change);
    unawaited(reveal());
  }

  String get group => index.groups.containsKey(widget.place.category)
      ? widget.place.category
      : 'source';
  String get person =>
      index.people.keys.elementAtOrNull(widget.place.person) ??
      index.people.keys.firstOrNull ??
      '';
  Map<(String, int), int> get offsets => widget.place.offsets;

  String _from(ReaderStrings w, Json source) {
    final page = widget.page, number = page.printed(source['chapter']);
    final name = chapterOfSource(w, page, source);
    if (source['highlighted'] != true) return name ?? w.studyFromYourReading;
    if (number != null) return w.studyChapterYourHighlight(number);
    return [?name, w.librarySearchYourHighlight].join('  ·  ');
  }

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final who = group == 'Characters' ? person : '';
    final items = who.isEmpty ? index.groups[group] : index.people[who];
    final key = (group, who.isEmpty ? 0 : widget.place.person);
    final at = items == null
        ? 0
        : (offsets[key] ?? 0).clamp(0, items.length - 1);
    final source = items == null
        ? widget.source
        : widget.page.sources[items[at]];
    final tones = Tones.of(context);
    final w = context.words;
    final d = displayOf(context);
    final phone = d.readerChrome;
    final inBook = studyShowsBook(context);
    final categories = {
      'source': w.studyPassage,
      for (final k in index.groups.keys) k: _categoryLabel(w, k),
    };
    void choose(String s) => select(() => widget.place.category = s);
    final readLink = action(
      w.studyReadPassage,
      Icons.menu_book_outlined,
      () {
        widget.place.returnToEvidence = group != 'source';
        widget.read(source);
      },
      focusNode: readButton,
      tint: inBook ? GlassSurface.selection(context) : null,
      tv: tv,
      flat: true,
    );
    final inline =
        phone &&
        items == null &&
        MediaQuery.textScalerOf(context).scale(16) <= 20;
    final names =
        (source['names'] as List?)?.cast<String>().toSet() ?? <String>{};
    return Container(
      decoration: inBook
          ? null
          : BoxDecoration(
              color: tones.surface(context),
              borderRadius: BorderRadius.circular(
                tv ? 32 : onPhone(context, UiCorner.card, 22),
              ),
            ),
      padding: inBook ? EdgeInsets.zero : EdgeInsets.all(tv ? 28 : 17),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (index.groups.isNotEmpty) ...[
            if (phone && categories.length <= 3)
              StudyChoice(categories, group, choose)
            else
              Options(
                categories,
                group,
                choose,
                semantics: {'Contrast': w.clientEarlierPassages},
              ),
            gap(phone ? 6 : 14),
          ],
          if (who.isNotEmpty) ...[
            EvidencePeople(
              index.people,
              person,
              (i) => select(() => widget.place.person = i),
            ),
            gap(14),
          ],
          Row(
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(
                      _from(w, source),
                      tv ? 23 : 15,
                      color: muted,
                      bold: true,
                    ),
                    if (items != null && items.length > 1)
                      text(
                        who.isEmpty
                            ? w.studyMomentNOfM(at + 1, items.length)
                            : w.studyPassageNOfM(at + 1, items.length),
                        tv ? 22 : 14,
                        color: muted,
                        phone: PhoneText.second,
                      ),
                  ],
                ),
              ),
              if (inline)
                Flexible(
                  child: inBook
                      ? Align(
                          alignment: AlignmentDirectional.centerEnd,
                          child: readLink,
                        )
                      : readLink,
                ),
              if (items != null && items.length > 1) ...[
                IconButton(
                  tooltip: w.studyEarlierPassage,
                  iconSize: tv ? 32 : 24,
                  onPressed: at == 0
                      ? null
                      : () => select(() => offsets[key] = at - 1),
                  icon: const WpGlyph(Icons.chevron_left),
                ),
                IconButton(
                  tooltip: w.studyLaterPassage,
                  iconSize: tv ? 32 : 24,
                  onPressed: at == items.length - 1
                      ? null
                      : () => select(() => offsets[key] = at + 1),
                  icon: const WpGlyph(Icons.chevron_right),
                ),
              ],
            ],
          ),
          if (group == 'Connections' && names.length >= 2) ...[
            gap(12),
            text(
              w.studyNamedTogether,
              tv ? 22 : 14,
              color: muted,
              phone: PhoneText.second,
            ),
            text(
              names.join('  ·  '),
              tv ? 25 : 16,
              bold: true,
              phone: PhoneText.body,
            ),
          ],
          if (group != 'source' || widget.shownQuote != source['quote']) ...[
            gap(inline ? 2 : 12),
            if (inBook)
              PassageInset(QuotedLine(source['quote'] as String, who))
            else
              QuotedLine(source['quote'] as String, who),
          ],
          if (!inline) ...[gap(8), readLink],
        ],
      ),
    );
  }
}

class QuotedLine extends StatelessWidget {
  const QuotedLine(this.quote, this.term, {super.key, this.detail = false});
  final String quote, term;
  final bool detail;
  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final spans = <TextSpan>[];
    var at = 0;
    final hits = detail && term.isNotEmpty
        ? RegExp(
            RegExp.escape(term),
            caseSensitive: false,
          ).allMatches(quote).take(1)
        : _mentions(quote, term);
    for (final m in hits) {
      spans.add(TextSpan(text: quote.substring(at, m.start)));
      spans.add(
        TextSpan(
          text: m[0],
          style: TextStyle(color: tones.accent, fontWeight: FontWeight.w600),
        ),
      );
      at = m.end;
    }
    spans.add(TextSpan(text: quote.substring(at)));
    return Semantics(
      liveRegion: true,
      child: Text.rich(
        TextSpan(children: spans),
        style: type(
          displayOf(context).couch ? 29 : onPhone(context, 17, 19),
          book: true,
          height: 1.45,
          color: tones.ink,
        ),
      ),
    );
  }
}
