import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/discovery.dart' show items;
import '../../data/word_lookup.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../tv/pause/people.dart';
import 'card.dart';
import 'desk.dart';
import 'passage.dart';

enum _Did { highlighted, shown }

PersonMet? personNamed(List<PersonMet> met, String word) {
  final said = word.replaceFirst(RegExp(r"['’]s$"), '');
  if (said.length < 2 || said[0] == said[0].toLowerCase()) return null;
  return met
      .where((one) => one.name.split(RegExp(r'\s+')).contains(said))
      .firstOrNull;
}

Future<void> lookUpOnTv(
  BuildContext context,
  RemoteDesk desk,
  TvPassage passage,
  PickedWord word,
) async {
  final lines = passage.lines;
  if (lines == null) return;
  passage.hold();
  try {
    final person = personNamed(passage.met, word.text);
    final did = await showPanel<_Did>(
      context,
      person == null
          ? _Word(desk, lines, word)
          : _People(desk, lines.book, passage.met, person),
    );
    if (!context.mounted || did == null) return;
    toast(context, switch (did) {
      _Did.highlighted => context.words.remoteHighlighted,
      _Did.shown => context.words.remoteShownOn(desk.now?.name ?? ''),
    });
  } finally {
    passage.goOn();
  }
}

class _Word extends StatefulWidget {
  const _Word(this.desk, this.lines, this.word);
  final RemoteDesk desk;
  final TvLines lines;
  final PickedWord word;

  @override
  State<_Word> createState() => _WordState();
}

class _WordState extends State<_Word> {
  late final _asked = WordLookup(
    widget.desk.session.api,
    widget.desk.session.reader.id,
    widget.lines.book,
    widget.lines.edition,
    widget.lines.href,
    widget.word,
  ).fetch();
  bool _saving = false;

  Future<void> _highlight() async {
    if (_saving) return;
    setState(() => _saving = true);
    final lines = widget.lines, range = widget.word.range;
    try {
      await widget.desk.session.notes.create(
        lines.book,
        href: lines.href,
        text: lines.text,
        start: range.start,
        end: range.end,
        body: '',
        chapter: widget.desk.now?.number,
      );
      Haptics.success();
      if (mounted) Navigator.pop(context, _Did.highlighted);
    } on Object catch (e) {
      if (!mounted) return;
      setState(() => _saving = false);
      toast(context, humanError(e));
    }
  }

  void _show(Json said) {
    Haptics.set();
    widget.desk.card(
      TvCard(
        widget.word.text,
        said['definition'] as String,
        note: said['partOfSpeech'] as String?,
      ),
    );
    Navigator.pop(context, _Did.shown);
  }

  @override
  Widget build(BuildContext context) => FutureBuilder<Json>(
    future: _asked,
    builder: (context, reply) {
      final w = context.words, tones = Tones.of(context);
      final said = reply.data, meaning = said?['definition'] as String?;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          Semantics(
            header: true,
            child: text(
              widget.word.text,
              28,
              book: true,
              weight: FontWeight.w600,
              lines: 2,
            ),
          ),
          if (said?['partOfSpeech'] case final String part) ...[
            gap(4),
            text(part, 15, color: tones.secondary),
          ],
          gap(14),
          Semantics(
            liveRegion: true,
            child: reply.connectionState != ConnectionState.done
                ? const Align(
                    alignment: AlignmentDirectional.centerStart,
                    child: SizedBox.square(
                      dimension: 22,
                      child: CircularProgressIndicator.adaptive(),
                    ),
                  )
                : text(
                    meaning ??
                        (reply.hasError
                            ? humanError(reply.error!)
                            : said?['defineReason'] as String? ??
                                  w.remoteNoDefinition),
                    17,
                    height: 1.4,
                    color: meaning == null ? tones.secondary : tones.ink,
                  ),
          ),
          gap(14),
          const _OnlyHere(),
          gap(18),
          _Pair(
            _Choice(
              w.readerOriginalHighlight,
              Icons.border_color_outlined,
              _saving ? null : _highlight,
            ),
            widget.desk.now?.can('card') ?? false
                ? _Choice(
                    w.remoteShowOnTv,
                    Icons.tv,
                    meaning == null ? null : () => _show(said!),
                  )
                : null,
          ),
        ],
      );
    },
  );
}

class _People extends StatefulWidget {
  const _People(this.desk, this.book, this.met, this.first);
  final RemoteDesk desk;
  final String book;
  final List<PersonMet> met;
  final PersonMet first;

  @override
  State<_People> createState() => _PeopleState();
}

class _PeopleState extends State<_People> {
  late PersonMet? _shown = widget.first;
  final _known = <String, Future<Json?>>{};

  Future<Json?> _about(String name) => _known[name] ??= () async {
    try {
      return await widget.desk.session.api.get(
        Operation.readerXrayPerson,
        path: {'id': widget.book},
        query: {'name': name},
      );
    } on ApiFailure catch (_) {
      return null;
    }
  }();

  @override
  Widget build(BuildContext context) => AnimatedSize(
    duration: motion(context, 240),
    curve: Curves.easeOutCubic,
    alignment: Alignment.topCenter,
    child: switch (_shown) {
      final person? => _person(context, person),
      null => _all(context),
    },
  );

  Widget _all(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    mainAxisSize: MainAxisSize.min,
    children: [
      Semantics(
        header: true,
        child: text(context.words.remotePeopleSoFar, 22, bold: true),
      ),
      gap(10),
      for (final one in widget.met)
        Press(
          one.name,
          () => setState(() => _shown = one),
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 8),
            child: Row(
              spacing: 14,
              children: [
                _Initial(one.name, 42),
                Expanded(
                  child: text(one.name, 17, weight: FontWeight.w600, lines: 1),
                ),
                WpGlyph(
                  Icons.chevron_right,
                  size: 18,
                  color: Tones.of(context).secondary,
                ),
              ],
            ),
          ),
          grow: false,
          feel: true,
        ),
    ],
  );

  Widget _person(BuildContext context, PersonMet person) => FutureBuilder(
    key: ValueKey(person.name),
    future: _about(person.name),
    builder: (context, reply) {
      final w = context.words, tones = Tones.of(context);
      final first = reply.data?['firstChapter'];
      final moments = reply.data == null
          ? const <Json>[]
          : items(reply.data!, 'moments');
      final chapter = moments
          .where((m) => m['href'] == person.href)
          .firstOrNull?['chapter'];
      final since = first == null
          ? w.remoteUpToTheTv
          : w.remoteSinceChapter('$first');
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            spacing: 16,
            children: [
              _Initial(person.name, 58),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 3,
                  children: [
                    Semantics(
                      header: true,
                      child: text(person.name, 22, bold: true, lines: 2),
                    ),
                    text(since, 15, color: tones.secondary, lines: 2),
                  ],
                ),
              ),
            ],
          ),
          gap(18),
          DecoratedBox(
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(UiCorner.sheet),
              color: tones.ink.withValues(alpha: .08),
            ),
            child: Padding(
              padding: const EdgeInsets.fromLTRB(16, 14, 16, 16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 6,
                children: [
                  text(
                    [
                      w.remoteLastSeen,
                      if (chapter != null) w.libraryChapter(chapter),
                    ].join(' · '),
                    14,
                    weight: FontWeight.w600,
                    color: tones.secondary,
                  ),
                  text(person.quote, 18, book: true, height: 1.4),
                ],
              ),
            ),
          ),
          gap(14),
          const _OnlyHere(),
          gap(18),
          _Pair(
            _Choice(
              w.remoteAllPeople,
              Icons.person_outline,
              () => setState(() => _shown = null),
            ),
            widget.desk.now?.can('card') ?? false
                ? _Choice(w.remoteShowOnTv, Icons.tv, () {
                    Haptics.set();
                    widget.desk.card(
                      TvCard(person.name, person.quote, note: since),
                    );
                    Navigator.pop(context, _Did.shown);
                  })
                : null,
          ),
        ],
      );
    },
  );
}

class _OnlyHere extends StatelessWidget {
  const _OnlyHere();

  @override
  Widget build(BuildContext context) => text(
    context.words.remoteOnlyHere,
    15,
    color: Tones.of(context).secondary,
  );
}

class _Initial extends StatelessWidget {
  const _Initial(this.name, this.size);
  final String name;
  final double size;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: DecoratedBox(
      decoration: const BoxDecoration(
        shape: BoxShape.circle,
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Color(0xff8ba0c4), Color(0xff566c93)],
        ),
      ),
      child: SizedBox.square(
        dimension: size,
        child: Center(
          child: Text(
            name.characters.first.toUpperCase(),
            textScaler: TextScaler.noScaling,
            style: type(
              size * .42,
              weight: FontWeight.w600,
              color: Colors.white,
            ),
          ),
        ),
      ),
    ),
  );
}

class _Pair extends StatelessWidget {
  const _Pair(this.first, this.second);
  final Widget first;
  final Widget? second;

  @override
  Widget build(BuildContext context) => switch (second) {
    null => first,
    final second when MediaQuery.textScalerOf(context).scale(1) > 1.4 => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 10,
      children: [first, second],
    ),
    final second => Row(
      spacing: 10,
      children: [
        Expanded(child: first),
        Expanded(child: second),
      ],
    ),
  };
}

class _Choice extends StatelessWidget {
  const _Choice(this.label, this.icon, this.run);
  final String label;
  final IconData icon;
  final VoidCallback? run;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final face = Container(
      constraints: const BoxConstraints(minHeight: 48),
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(UiCorner.floating),
        color: ink.withValues(alpha: .12),
      ),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.center,
        spacing: 9,
        children: [
          WpGlyph(icon, size: 20, color: ink),
          Flexible(child: text(label, 17, weight: FontWeight.w600, lines: 1)),
        ],
      ),
    );
    final act = run;
    return act == null
        ? Semantics(
            button: true,
            enabled: false,
            label: label,
            excludeSemantics: true,
            child: Opacity(opacity: .4, child: face),
          )
        : Press(label, act, face, grow: false, feel: true);
  }
}
