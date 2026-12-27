import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../domain/test_me.dart';
import '../kit.dart';
import '../ui/cut_words.dart';
import 'asking_page.dart';
import 'components.dart';
import 'front/couch/look.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'looking_back/couch.dart';
import 'looking_back/heading.dart';
import 'past_chapter.dart';
import 'quiet/desk.dart';
import 'quiet/waiting.dart';
import 'study/book_intro.dart';
import 'study/phone_page.dart';
import 'test_me/open.dart';

class Debrief extends StatefulWidget {
  const Debrief(
    this.session,
    this.book,
    this.chapter,
    this.read, {
    this.keep,
    this.quiet,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final PastChapter chapter;
  final void Function(String href, int offset) read;
  final VoidCallback? keep;
  final QuietDesk? quiet;
  @override
  State<Debrief> createState() => _Debrief();
}

class _Debrief extends State<Debrief> {
  late Future<Json> result = fetch();
  final pending = <String>{}, saved = <String>{};
  final keys = <String, String>{};
  TestRound? round;

  @override
  void initState() {
    super.initState();
    unawaited(_rounds());
  }

  Future<void> _rounds() async {
    final found = await testRoundFor(widget.session, widget.book);
    if (mounted && found != null) setState(() => round = found);
  }

  Future<void> _test(TestRound round) async {
    final left = await openTestMe(
      context,
      widget.session,
      widget.book,
      round,
      reads: true,
    );
    if (!mounted || left == null) return;
    switch (left.line) {
      case final line?:
        widget.read(line.href, line.start);
      case null:
        _keep();
    }
  }

  void _keep() => switch (widget.keep) {
    final keep? => keep(),
    null => Navigator.pop(context),
  };

  Future<Json> fetch() => widget.session.browse.debrief(
    widget.book.id,
    widget.chapter.filed,
    widget.chapter.at,
  );
  Future<void> save(Json item, String key) async {
    if (pending.contains(key) || saved.contains(key)) return;
    setState(() => pending.add(key));
    try {
      final quote = item['quote'] as String;
      await widget.session.notes.add(widget.book.id, {
        'id': keys.putIfAbsent(key, () => const Uuid().v4()),
        'href': item['href'],
        'start': item['start'],
        'end': item['end'],
        'quote': quote.endsWith('…')
            ? quote.substring(0, quote.length - 1)
            : quote,
        'body': '',
        'chapter': ?widget.chapter.number,
      });
      saved.add(key);
      if (mounted && !displayOf(context).mobile) {
        toast(context, context.words.studyDebriefSaved);
      }
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => pending.remove(key));
    }
  }

  void ask(String prompt) {
    if (!widget.session.reader.canAsk) return;
    unawaited(
      showPage<void>(
        context,
        askingPage(
          context,
          widget.session,
          context.words.appTabAsk,
          book: widget.book,
          question: prompt,
        ),
        location: ReaderLocation(['ask', widget.book.id]),
      ),
    );
  }

  String _name() => widget.chapter.name(context.words);

  String question(Json item) {
    final w = context.words;
    final names = (item['names'] as List? ?? []).take(3).toList();
    if (names.isNotEmpty) {
      final last = '${names.last}';
      final who = names.length == 1
          ? last
          : w.settingsListAnd(names.take(names.length - 1).join(', '), last);
      return w.notesMomentWho(who, _name());
    }
    final quote = (item['quote'] as String).characters.take(160).join();
    return w.notesMomentQuote(_name(), quote);
  }

  Widget moment(Json item, bool tv) {
    final key = '${item['href']}#${item['start']}';
    final short = displayOf(context).short;
    return Container(
      padding: EdgeInsets.all(
        tv
            ? 32
            : short
            ? 14
            : 20,
      ),
      margin: const EdgeInsets.only(bottom: 16),
      decoration: BoxDecoration(
        color: Tones.of(context).control,
        borderRadius: BorderRadius.circular(tv ? 26 : 18),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(
            headingOf(context.words, item),
            tv ? 22 : 15,
            lines: 2,
            bold: true,
          ),
          gap(short ? 6 : 12),
          CutWords(
            (item['shown'] ?? item['quote']) as String,
            typeOn(
              context,
              tv ? 28 : 18,
              book: true,
              height: 1.45,
              phone: PhoneText.lead,
            ),
            lines: 6,
          ),
          gap(short ? 8 : 16),
          Wrap(
            spacing: 10,
            runSpacing: 8,
            children: [
              if (item['kind'] != 'note')
                if (saved.contains(key))
                  Semantics(
                    liveRegion: true,
                    child: Padding(
                      padding: const EdgeInsets.symmetric(
                        vertical: 12,
                        horizontal: 6,
                      ),
                      child: text(
                        context.words.libraryFilterSaved,
                        16,
                        weight: FontWeight.w500,
                        phone: PhoneText.body,
                      ),
                    ),
                  )
                else if (pending.contains(key))
                  const CircularProgressIndicator.adaptive()
                else
                  action(
                    context.words.commonSave,
                    Icons.edit_note,
                    () => save(item, key),
                    tv: tv,
                  ),
              if (widget.session.reader.canAsk)
                action(
                  context.words.appTabAsk,
                  null,
                  () => ask(question(item)),
                  tv: tv,
                ),
              action(
                context.words.studyReadIt,
                null,
                () => widget.read(item['href'] as String, item['start'] as int),
                tv: tv,
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget? _waiting() => switch (widget.quiet) {
    final desk? => QuietWaiting(
      desk,
      widget.chapter,
      go: (href, start) async => widget.read(href, start),
    ),
    null => null,
  };

  Widget _couch(BuildContext context) => CouchPage(
    widget.session,
    widget.book,
    Pending(
      result,
      (data) {
        final asks = widget.session.reader.canAsk, round = this.round;
        String key(Json item) => '${item['href']}#${item['start']}';
        return CouchLookBack(
          widget.session,
          widget.book,
          chapter: _name(),
          moments: items(data, 'moments'),
          met: (data['met'] as List? ?? const []).cast<String>(),
          acts: (
            kept: (item) => saved.contains(key(item)),
            save: (item) => unawaited(save(item, key(item))),
            read: (item) =>
                widget.read(item['href'] as String, item['start'] as int),
            ask: asks ? (item) => ask(question(item)) : null,
            recap: asks
                ? () => ask(context.words.notesMomentRecap(_name()))
                : null,
            test: round == null ? null : () => unawaited(_test(round)),
            onward: _keep,
          ),
        );
      },
      retry: () => setState(() {
        result = fetch();
      }),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), tv = d.couch;
    final phone = d.mobile && !d.short;
    if (tv) return _couch(context);
    return studyPage(
      context,
      widget.session,
      widget.book,
      _name(),
      Builder(
        builder: (context) => Pending(
          result,
          (data) {
            final moments = items(data, 'moments'),
                met = (data['met'] as List?) ?? [];
            final footer = Wrap(
              alignment: WrapAlignment.center,
              spacing: 12,
              runSpacing: 10,
              children: [
                if (widget.session.reader.canAsk)
                  action(
                    context.words.libraryHomeRecap,
                    null,
                    () => ask(context.words.notesMomentRecap(_name())),
                    tv: tv,
                  ),
                if (round case final round?)
                  action(
                    context.words.testMe,
                    null,
                    () => unawaited(_test(round)),
                    tv: tv,
                  ),
                action(
                  context.words.studyKeepReading,
                  null,
                  _keep,
                  tv: tv,
                  primary: true,
                  first: tv,
                ),
              ],
            );
            if (d.sidePanels) {
              return LayoutBuilder(
                builder: (context, bounds) => SingleChildScrollView(
                  padding: const EdgeInsets.all(20),
                  child: ConstrainedBox(
                    constraints: BoxConstraints(
                      minHeight: (bounds.maxHeight - 40).clamp(
                        0,
                        double.infinity,
                      ),
                    ),
                    child: StudySpread(
                      StudyBookIntro(
                        widget.session,
                        widget.book,
                        action: footer,
                      ),
                      Column(
                        mainAxisSize: MainAxisSize.min,
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          ?_waiting(),
                          text(
                            context.words.studyChapterComplete,
                            27,
                            bold: true,
                            tracking: -.8,
                            phone: PhoneText.title,
                          ),
                          if (met.isNotEmpty) ...[
                            gap(8),
                            text(
                              context.words.studyDebriefMet(met.join(', ')),
                              17,
                              color: muted,
                            ),
                          ],
                          gap(18),
                          for (final item in moments) moment(item, false),
                        ],
                      ),
                    ),
                  ),
                ),
              );
            }
            return Align(
              alignment: Alignment.topCenter,
              child: ConstrainedBox(
                constraints: BoxConstraints(maxWidth: tv ? 1210 : 840),
                child: Column(
                  children: [
                    Expanded(
                      child: ListView(
                        padding: flowInsets(
                          context,
                          EdgeInsets.symmetric(
                            horizontal: onPhone(context, UiEdge.page, 18),
                            vertical: d.short ? 8 : 18,
                          ),
                        ),
                        children: [
                          if (phone)
                            StudyBookIntro(
                              widget.session,
                              widget.book,
                              caption: met.isEmpty ? null : met.join('  ·  '),
                            )
                          else
                            text(
                              widget.book.title,
                              tv ? 34 : 22,
                              label: true,
                              lines: 2,
                              phone: PhoneText.lead,
                            ),
                          gap(d.short ? 6 : 18),
                          ?_waiting(),
                          if (!phone && met.isNotEmpty) ...[
                            Text(
                              context.words.studyDebriefMet(met.join(', ')),
                              style: TextStyle(
                                fontSize: tv ? 24 : onPhone(context, 17, 16),
                              ),
                            ),
                            gap(d.short ? 8 : 14),
                          ],
                          if (moments.isEmpty) ...[
                            text(
                              context.words.studyChapterComplete,
                              tv ? 40 : 24,
                              label: true,
                              phone: PhoneText.heading,
                            ),
                            gap(20),
                          ],
                          for (final item in moments) moment(item, tv),
                          if (d.mobile) gap(10),
                          if (tv || d.mobile) footer,
                        ],
                      ),
                    ),
                    if (!tv && !d.mobile)
                      ConstrainedBox(
                        constraints: BoxConstraints(
                          maxHeight: MediaQuery.sizeOf(context).height * .37,
                        ),
                        child: SingleChildScrollView(
                          primary: false,
                          padding: const EdgeInsets.fromLTRB(10, 8, 10, 14),
                          child: footer,
                        ),
                      ),
                  ],
                ),
              ),
            );
          },
          retry: () => setState(() {
            result = fetch();
          }),
        ),
      ),
    );
  }
}
