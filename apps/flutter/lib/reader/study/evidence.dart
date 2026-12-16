import '../i18n/language.dart';
import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../domain/study_page.dart';
import '../../kit.dart';
import '../components.dart';
import 'layout.dart';
import 'place.dart';

const _categories = {
  'Timeline': 'Timeline',
  'Contrast': 'Earlier',
  'Characters': 'People',
  'Connections': 'Together',
  'Highlights': 'Highlights',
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
      if (_categories.containsKey(k)) {
        groups.putIfAbsent(
          k,
          () => (b['sources'] as List).cast<int>().toSet().toList()..sort(),
        );
      }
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
  const Evidence(this.page, this.source, this.read, this.place, {super.key});
  final StudyPage page;
  final StudyPlace place;
  final Json source;
  final ValueChanged<Json> read;
  @override
  State<Evidence> createState() => _EvidenceState();
}

class _EvidenceState extends State<Evidence> {
  late final index = EvidenceIndex(widget.page);
  String get group => index.groups.containsKey(widget.place.category)
      ? widget.place.category
      : 'source';
  String get person =>
      index.people.keys.elementAtOrNull(widget.place.person) ??
      index.people.keys.firstOrNull ??
      '';
  Map<(String, int), int> get offsets => widget.place.offsets;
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
    return Container(
      decoration: BoxDecoration(
        color: tones.surface(context),
        borderRadius: BorderRadius.circular(tv ? 32 : 22),
      ),
      padding: EdgeInsets.all(tv ? 28 : 17),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (index.groups.isNotEmpty) ...[
            Options(
              {
                'source': 'Passage',
                for (final k in index.groups.keys) k: _categories[k]!,
              },
              group,
              (s) => setState(() => widget.place.category = s),
              semantics: const {'Contrast': 'Earlier passages'},
            ),
            gap(14),
          ],
          if (who.isNotEmpty) ...[
            Options(
              {for (final n in index.people.keys) n: n},
              person,
              (s) => setState(
                () =>
                    widget.place.person = index.people.keys.toList().indexOf(s),
              ),
            ),
            gap(14),
          ],
          text(
            'Chapter ${source['chapter']}',
            tv ? 23 : 15,
            color: muted,
            bold: true,
          ),
          gap(12),
          QuotedLine(source['quote'] as String, who),
          gap(12),
          if (items != null && items.length > 1)
            Row(
              children: [
                IconButton(
                  tooltip: context.words.clientPreviousPassage,
                  onPressed: at == 0
                      ? null
                      : () => setState(() => offsets[key] = at - 1),
                  icon: const Icon(Icons.chevron_left),
                ),
                Expanded(
                  child: text(
                    '${at + 1} of ${items.length}',
                    tv ? 23 : 15,
                    align: TextAlign.center,
                  ),
                ),
                IconButton(
                  tooltip: context.words.clientNextPassage,
                  onPressed: at == items.length - 1
                      ? null
                      : () => setState(() => offsets[key] = at + 1),
                  icon: const Icon(Icons.chevron_right),
                ),
              ],
            ),
          action(
            context.words.studyReadPassage,
            Icons.menu_book_outlined,
            () => widget.read(source),
            tv: tv,
            flat: true,
          ),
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
          displayOf(context).couch ? 29 : 19,
          book: true,
          height: 1.45,
          color: tones.ink,
        ),
      ),
    );
  }
}
