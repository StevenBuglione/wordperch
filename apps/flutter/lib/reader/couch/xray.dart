import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../data/discovery.dart';
import '../../data/reader_lookup.dart';
import '../../domain/lent_ai.dart';
import '../../domain/reader_citation.dart';
import '../../kit.dart';
import '../chapter_name.dart';
import '../components.dart';
import '../first_met.dart';
import '../i18n/language.dart';
import '../intelligence/problem_words.dart';
import '../listen_controller.dart';
import '../reading_session.dart';
import '../xray_person.dart' show Mentions, Moment, Question, XrayTarget;
import 'ai_off.dart';
import 'panes.dart';
import 'rows.dart';

class CouchXray extends StatefulWidget {
  const CouchXray(
    this.lookup,
    this.reader, {
    this.name,
    this.listening,
    this.lent,
    super.key,
  });
  final ReaderLookup lookup;
  final ReadingSession reader;
  final String? name;
  final ListenController? listening;
  final ValueListenable<LentAi>? lent;

  @override
  State<CouchXray> createState() => _CouchXrayState();
}

typedef _Met = ({Json page, Json book});

class _CouchXrayState extends State<CouchXray> {
  late final _trail = [?widget.name];
  final _rows = <String, FocusNode>{};
  late Future<_Met> _met = _load();
  final _people = <String, Future<Json>>{};
  bool _counting = false;

  @override
  void dispose() {
    for (final node in _rows.values) {
      node.dispose();
    }
    super.dispose();
  }

  Future<_Met> _load() async {
    final href = widget.reader.href;
    final (page, book) = await (
      widget.lookup.index('page', href, widget.reader.visiblePage),
      widget.lookup.index('book', href, null),
    ).wait;
    return (page: page, book: book);
  }

  Future<void> _countUp() async {
    if (_counting) return;
    setState(() => _counting = true);
    try {
      await widget.lookup.catchUp();
      if (mounted) setState(() => _met = _load());
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => _counting = false);
    }
  }

  FocusNode _node(String name) =>
      _rows.putIfAbsent(name, () => FocusNode(debugLabel: name));

  void _see(String name) => setState(() => _trail.add(name));

  void _back() {
    final left = _trail.last;
    setState(_trail.removeLast);
    WidgetsBinding.instance.addPostFrameCallback(
      (_) => _rows[left]?.requestFocus(),
    );
  }

  void _ask(String name, {required bool place}) {
    final words = context.words;
    Navigator.pop<XrayTarget>(
      context,
      Question(
        place ? words.readerXrayAskWhat(name) : words.readerXrayAskWho(name),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final player = widget.listening;
    final name = _trail.lastOrNull;
    return PopScope<XrayTarget>(
      canPop: name == null || _trail.length == 1 && widget.name != null,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) _back();
      },
      child: CallbackShortcuts(
        bindings: {
          if (player != null) ...{
            const SingleActivator(LogicalKeyboardKey.mediaPlayPause):
                player.toggle,
            const SingleActivator(LogicalKeyboardKey.mediaFastForward): () =>
                player.skip(1),
            const SingleActivator(LogicalKeyboardKey.mediaRewind): () =>
                player.skip(-1),
          },
        },
        child: name == null
            ? Pending(
                _met,
                _everyone,
                retry: () => setState(() => _met = _load()),
              )
            : Pending(
                _people[name] ??= widget.lookup.person(name),
                (person) => _Person(
                  widget.lookup,
                  name,
                  person,
                  lent: widget.lent,
                  reader: widget.reader,
                  see: _see,
                  node: _node,
                  ask: () => _ask(name, place: person['kind'] == 'place'),
                ),
                key: ValueKey(name),
                retry: () => setState(() => _people.remove(name)),
              ),
      ),
    );
  }

  Widget _everyone(_Met met) {
    final words = context.words;
    final here = items(met.page, 'entries');
    final names = {for (final e in here) e['name']};
    final others = [
      for (final e in items(met.book, 'entries'))
        if (!names.contains(e['name'])) e,
    ];
    final behind = met.book['behind'] == true;
    final started = met.book['upTo'] != null || behind;
    Widget row(Json e, {required bool now, required bool first}) {
      final name = e['name'] as String;
      final times = e['total'] as int? ?? 0;
      return CouchRow(
        name,
        () => _see(name),
        detail: now
            ? words.readerXrayLineSoFar(times, times)
            : metOnTv(words, times, e['firstChapter']),
        focusNode: _node(name),
        first: first,
        trailing: Icons.chevron_right,
      );
    }

    return ListView(
      padding: couchSidePadding(context),
      children: [
        Padding(
          padding: const EdgeInsets.only(left: CouchRow.inset, bottom: 6),
          child: couchTitle(words.readerXrayTitle),
        ),
        if (!started)
          ReadStep(
            text(words.readerXrayStartBody, CouchText.body, height: 1.4),
            first: true,
          ),
        if (behind) ...[
          Padding(
            padding: const EdgeInsets.symmetric(
              horizontal: CouchRow.inset,
              vertical: 14,
            ),
            child: text(
              words.readerXrayCatchUpBody,
              CouchText.small,
              color: muted,
              height: 1.4,
            ),
          ),
          CouchRow(
            _counting ? words.readerXrayCounting : words.readerXrayCountUp,
            () => unawaited(_countUp()),
            icon: Icons.check,
            first: here.isEmpty && others.isEmpty,
          ),
        ],
        if (started) ...[
          couchLabel(words.readerXrayScopePage),
          if (here.isEmpty)
            Padding(
              padding: const EdgeInsets.symmetric(
                horizontal: CouchRow.inset,
                vertical: 10,
              ),
              child: text(words.couchXrayNobodyHere, CouchText.body),
            ),
          for (final (i, e) in here.indexed) row(e, now: true, first: i == 0),
          if (others.isNotEmpty) couchLabel(words.couchXraySoFar),
          for (final (i, e) in others.indexed)
            row(e, now: false, first: here.isEmpty && i == 0),
          if (here.isEmpty && others.isEmpty && !behind)
            ReadStep(
              text(words.readerXrayEmptyBook, CouchText.body, height: 1.4),
              first: true,
            ),
        ],
      ],
    );
  }
}

EdgeInsets couchSidePadding(BuildContext context) {
  final safe = MediaQuery.viewPaddingOf(context);
  return EdgeInsets.only(top: safe.top, bottom: safe.bottom + 30);
}

class _Person extends StatefulWidget {
  const _Person(
    this.lookup,
    this.name,
    this.person, {
    required this.reader,
    required this.see,
    required this.node,
    required this.ask,
    required this.lent,
  });
  final ReaderLookup lookup;
  final String name;
  final Json person;
  final ValueListenable<LentAi>? lent;
  final ReadingSession reader;
  final ValueChanged<String> see;
  final FocusNode Function(String name) node;
  final VoidCallback ask;

  @override
  State<_Person> createState() => _PersonState();
}

class _PersonState extends State<_Person> {
  bool _costs = false;

  LentAi get _lent => widget.lent?.value ?? LentAi.everything;
  bool get _mayDescribe => _lent.any && (_lent.byUse || !_costs);

  Completer<void>? _request;
  late Json? _about = widget.person['about'] as Json?;
  Retold? _noticeSaid;
  String? get _notice => _noticeSaid?.call(shownWords);

  @override
  void dispose() {
    _stop();
    super.dispose();
  }

  void _stop() {
    final active = _request;
    _request = null;
    if (active != null && !active.isCompleted) active.complete();
  }

  Future<void> _describe(Json offer) async {
    if (_request != null) {
      setState(_stop);
      return;
    }
    final pending = Completer<void>();
    setState(() => _request = pending);
    try {
      final answer = await widget.lookup.describe(widget.name, offer, pending);
      if (!mounted || _request != pending) return;
      final about = answer['about'] as Json?;
      if (answer['name'] == widget.name && about?['written'] == true) {
        _about = about;
      } else {
        _noticeSaid = (w) => w.readerXrayUnverified;
      }
    } on Object catch (e) {
      if (mounted && _request == pending) {
        final problem = humanError(e);
        final off = problem == aiNotOnThisTv;
        _costs = off && _lent.any;
        _noticeSaid = off ? null : (_) => humanError(e);
      }
    } finally {
      if (mounted && _request == pending) setState(() => _request = null);
    }
  }

  void _jump(Json moment) {
    final href = moment['href'] as String;
    final start = moment['start'] as int;
    Navigator.pop<XrayTarget>(
      context,
      Moment(
        href,
        start,
        citation: ReaderCitation(
          widget.lookup.book,
          '$href#$start',
          moment['quote'] as String,
          end: moment['end'] as int?,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final person = widget.person;
    final moments = items(person, 'moments');
    final links = items(person, 'connections');
    final offer = person['offer'] as Json?;
    final total = person['total'] as int? ?? 0;
    final about = [
      if (_about case final Json info) ...[
        info['subtitle'],
        info['because'],
        ...(info['facts'] as List? ?? const <String>[]),
      ],
    ].whereType<String>().toList();
    return ListView(
      padding: couchSidePadding(context),
      children: [
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: CouchRow.inset),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 8,
            children: [
              Semantics(
                header: true,
                child: text(
                  widget.name,
                  CouchText.page,
                  bold: true,
                  tracking: -1.2,
                  lines: 2,
                  height: 1.1,
                ),
              ),
              text(
                person['firstChapter'] == null
                    ? words.readerXrayMentions(total, total)
                    : words.readerXrayMentionsFirst(
                        total,
                        total,
                        person['firstChapter'],
                      ),
                CouchText.small,
                color: muted,
              ),
            ],
          ),
        ),
        gap(20),
        for (final line in about)
          ReadStep(text(line, CouchText.body, height: 1.4)),
        if (_notice case final problem?)
          Padding(
            padding: const EdgeInsets.all(CouchRow.inset),
            child: Semantics(
              liveRegion: true,
              child: text(problem, CouchText.small, color: muted, height: 1.4),
            ),
          ),
        if (_about == null && _notice == null && offer != null)
          ListenableBuilder(
            listenable: Listenable.merge([widget.lent]),
            builder: (context, _) => _mayDescribe
                ? CouchRow(
                    _request == null
                        ? words.readerXrayDescribe
                        : words.readerXrayPreparing,
                    () => unawaited(_describe(offer)),
                    icon: Icons.auto_awesome_outlined,
                  )
                : CouchAiOff(byUse: _lent.any),
          ),
        CouchRow(
          words.readerXrayAskAbout,
          widget.ask,
          icon: Icons.forum_outlined,
          first: true,
        ),
        CouchRow(
          words.readerXrayAllMentions,
          () => Navigator.pop<XrayTarget>(context, Mentions(widget.name)),
          icon: Icons.search,
        ),
        if (moments.isNotEmpty) couchLabel(words.couchXrayPassages),
        for (final moment in moments)
          CouchRow(
            moment['quote'] as String,
            () => _jump(moment),
            detail: chapterOfPassage(words, widget.reader, moment),
            serif: true,
            lines: 4,
          ),
        if (links.isNotEmpty) couchLabel(words.readerXrayOftenWith),
        for (final link in links)
          CouchRow(
            link['name'] as String,
            () => widget.see(link['name'] as String),
            detail: words.readerXrayShared(link['together']),
            focusNode: widget.node(link['name'] as String),
            trailing: Icons.chevron_right,
          ),
      ],
    );
  }
}
