import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/book_outline.dart';
import '../../domain/study_page.dart';
import '../../kit.dart';
import '../chapter_name.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'book_intro.dart';
import 'layout.dart';
import 'phone_page.dart';

class RecapSetup extends StatefulWidget {
  const RecapSetup(
    this.initial,
    this.scopes,
    this.start, {
    required this.title,
    this.intro,
    super.key,
  });
  final String title;
  final Widget? intro;
  final Json initial, scopes;
  final ValueChanged<Json> start;
  @override
  State<RecapSetup> createState() => _RecapSetupState();
}

class _RecapSetupState extends State<RecapSetup> {
  Json get data => widget.scopes;
  late final chapter = widget.initial['chapter'] as int?;
  late final end = data['upTo'] as int;
  late final current = data['current'] as Json?;
  late final since = data['since'] as Json?;
  late String scope = chapter != null
      ? 'chapter'
      : since != null
      ? 'since'
      : 'all';
  late String depth = switch (widget.initial['depth']) {
    'deep' => 'deep',
    'standard' when displayOf(context).readerChrome => 'standard',
    _ => 'quick',
  };
  String name = '';
  int? printed(int? number) =>
      printedChapter(number, numbered: data['numbered'] as bool? ?? true);

  String here(ReaderStrings w) {
    final title = (current?['title'] as String?)?.trim() ?? '';
    final number = printed(end);
    if (number == null || title.isEmpty || chapterHeading(title) != null) {
      return namedChapter(w, number, title) ?? w.studyRecapScopeChapter;
    }
    return w.studyChapterTitled(number, title);
  }

  String other(ReaderStrings w) => switch (printed(chapter)) {
    final number? => w.studyChapter(number),
    null => w.studyRecapScopeChapter,
  };

  String boundary(ReaderStrings w) {
    if (scope == 'chapter') {
      return chapter == null || chapter == end ? here(w) : other(w);
    }
    final from = scope == 'since' ? printed(since?['from'] as int?) : 1;
    if (from == null || printed(end) == null) {
      return scope == 'since' ? w.studyRecapScopeSince : w.readerXraySoFar;
    }
    return from == end
        ? w.tvReaderUpToChapter(end)
        : w.studyChaptersRange(from, end);
  }

  void start() => widget.start({
    'mode': 'recap',
    'depth': depth,
    'choice': ?widget.initial['choice'],
    if (scope == 'chapter') 'chapter': ?chapter ?? current?['from'],
    if (scope == 'since') 'from': ?since?['from'],
    if (name.isNotEmpty) 'person': name,
  });
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), tv = d.couch, phone = d.readerChrome;
    final w = context.words;
    Widget choose(
      Map<String, String> values,
      String selected,
      ValueChanged<String> select,
    ) => phone
        ? StudyChoice(values, selected, select)
        : Options(values, selected, select);
    final names = (data['people'] as List? ?? const []).cast<String>();
    final compact = d.short || d.compactTablet;
    Widget heading(String s) => Padding(
      padding: EdgeInsets.only(top: compact ? 8 : 22, bottom: 8),
      child: text(s, tv ? 29 : 17, bold: true),
    );
    final coverage = <Widget>[
      heading(context.words.studyRecapCover),
      choose(
        {
          'chapter': chapter != null && chapter != end
              ? other(w)
              : w.studyRecapScopeChapter,
          if (since != null) 'since': w.studyRecapScopeSince,
          'all': w.studyRecapScopeAll,
        },
        scope,
        (s) => setState(() => scope = s),
      ),
      gap(8),
      Semantics(
        liveRegion: true,
        child: text(boundary(w), tv ? 24 : 15, color: muted),
      ),
      heading(context.words.studyRecapLength),
      choose(
        {
          'quick': w.studyRecapBrief,
          if (phone) 'standard': w.studyDepthStandard,
          'deep': w.studyRecapDetailed,
        },
        depth,
        (s) => setState(() => depth = s),
      ),
    ];
    final perspective = <Widget>[
      if (names.isNotEmpty) ...[
        heading(context.words.studyRecapPerspective),
        choose(
          {'': w.studyRecapBookOrder, for (final n in names) n: n},
          name,
          (s) => setState(() => name = s),
        ),
      ],
      gap(compact ? 12 : 24),
      text(context.words.studyRecapPrivacy, tv ? 22 : 15, color: muted),
      gap(16),
      SizedBox(
        width: phone ? double.infinity : null,
        child: action(
          context.words.studyRecap,
          Icons.auto_stories_outlined,
          start,
          tv: tv,
          primary: true,
          first: tv,
          size: phone ? 52 : null,
        ),
      ),
    ];
    Widget section(List<Widget> items) =>
        Column(crossAxisAlignment: CrossAxisAlignment.start, children: items);
    if (d.short) return StudyColumns(section(coverage), section(perspective));
    final intro = d.sidePanels || tv ? widget.intro : null;
    final form = section([
      if (tv) text(w.studyCatchMeUp, 44, bold: true, phone: PhoneText.page),
      if (phone) ...[
        if (studyShowsBook(context))
          StudyHeading(w.studyRecap)
        else
          text(
            w.studyRecap,
            27,
            tracking: -.8,
            bold: true,
            phone: PhoneText.title,
          ),
        if (intro == null && !studyShowsBook(context)) ...[
          gap(5),
          text(widget.title, 18, color: muted, lines: 2, phone: PhoneText.body),
        ],
        if (!d.compactTablet) gap(8),
      ],
      ...coverage,
      ...perspective,
    ]);
    return intro == null ? form : StudySpread(intro, form);
  }
}
