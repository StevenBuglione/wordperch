import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/tv_people.dart';
import '../../kit.dart';
import '../../ui/couch/button.dart';
import '../../ui/couch/notice.dart';
import '../../ui/couch/people.dart';
import '../../ui/couch/standing.dart';
import '../../ui/leave_page.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../cover_wall.dart';
import '../i18n/language.dart';
import '../primary_bar.dart';
import '../session_host.dart';
import 'rows.dart';

Future<void> readAs(
  BuildContext context,
  TvPeople people,
  TvPerson person,
) async {
  try {
    final reply = await people.take(person);
    if (!context.mounted) return;
    switch (reply) {
      case TurnReply.open:
        await letIn(context, people, person);
      case TurnReply.asks || TurnReply.refused:
        await showPage<void>(context, IsItYou(people, person));
      case TurnReply.gone:
        showCouchNotice(context, context.words.whoGone(person.name));
    }
  } on Object catch (e) {
    if (context.mounted) showCouchNotice(context, humanError(e));
  }
}

Future<void> letIn(
  BuildContext context,
  TvPeople people,
  TvPerson person,
) async {
  if (person.place == people.place) {
    SessionHost.finish(context);
  } else {
    await people.show(person);
  }
}

Widget personFace(TvPerson person, double size) => ExcludeSemantics(
  child: AccountPortrait(person.name, size, tint: person.place),
);

Widget _plus(BuildContext context, double size) => Container(
  width: size,
  height: size,
  alignment: Alignment.center,
  decoration: BoxDecoration(
    color: Tones.of(context).ink.withValues(alpha: .14),
    shape: BoxShape.circle,
  ),
  child: WpGlyph(Icons.add_rounded, size: size * .5),
);

class PeopleMenu extends StatefulWidget {
  const PeopleMenu(
    this.people, {
    required this.first,
    required this.close,
    required this.account,
    super.key,
  });
  final TvPeople people;
  final FocusNode first;
  final VoidCallback close, account;

  @override
  State<PeopleMenu> createState() => _PeopleMenuState();
}

class _PeopleMenuState extends State<PeopleMenu> {
  TvPeople get people => widget.people;

  @override
  void initState() {
    super.initState();
    unawaited(people.refresh());
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: people,
    builder: (context, _) {
      final words = context.words;
      final now = people.now;
      return CouchPeople(words.whoReads, first: widget.first, [
        for (final one in people.all)
          (
            name: one.name,
            said: one.place == now?.place
                ? words.whoIsReading(one.name)
                : one.asks
                ? words.whoAsksFirst(one.name)
                : one.name,
            face: personFace(one, 54),
            mark: one.place == now?.place
                ? Icons.check_rounded
                : one.asks
                ? Icons.lock_outline
                : null,
            here: one.place == now?.place,
            run: one.place == now?.place
                ? widget.account
                : () => unawaited(readAs(context, people, one)),
          ),
        (
          name: words.whoElse,
          said: words.whoElse,
          face: _plus(context, 54),
          mark: null,
          here: false,
          run: () => unawaited(people.add()),
        ),
      ]);
    },
  );
}

class WhoReads extends StatelessWidget {
  const WhoReads(this.api, this.people, {super.key});
  final Api api;
  final TvPeople people;

  @override
  Widget build(BuildContext context) => CoverWall(
    api,
    ListenableBuilder(
      listenable: people,
      builder: (context, _) {
        final words = context.words;
        return Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            couchTitle(words.whoReads),
            gap(64),
            SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsets.symmetric(horizontal: 80, vertical: 20),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 36,
                children: [
                  for (final (i, one) in people.all.indexed)
                    _Seat(
                      one.name,
                      one.asks ? words.whoAsksFirst(one.name) : one.name,
                      personFace(one, 168),
                      () => unawaited(readAs(context, people, one)),
                      first: i == 0,
                      locked: one.asks,
                    ),
                  _Seat(
                    words.whoElse,
                    words.whoElse,
                    _plus(context, 168),
                    () => unawaited(people.add()),
                  ),
                ],
              ),
            ),
          ],
        );
      },
    ),
  );
}

class _Seat extends StatelessWidget {
  const _Seat(
    this.name,
    this.said,
    this.face,
    this.run, {
    this.first = false,
    this.locked = false,
  });
  final String name, said;
  final Widget face;
  final VoidCallback run;
  final bool first, locked;

  @override
  Widget build(BuildContext context) => Press(
    said,
    run,
    Builder(
      builder: (context) => SizedBox(
        width: 260,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 28),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              face,
              gap(22),
              text(
                name,
                CouchText.body,
                weight: Standing.of(context)
                    ? FontWeight.w600
                    : FontWeight.w500,
                align: TextAlign.center,
                lines: 2,
              ),
              if (locked) ...[
                gap(10),
                const WpGlyph(Icons.lock_outline, size: 26),
              ],
            ],
          ),
        ),
      ),
    ),
    radius: 40,
    first: first,
  );
}

class IsItYou extends StatefulWidget {
  const IsItYou(this.people, this.person, {super.key});
  final TvPeople people;
  final TvPerson person;

  static const pace = Duration(seconds: 2);
  static const patience = Duration(minutes: 3);

  @override
  State<IsItYou> createState() => _IsItYouState();
}

enum _Ask { waits, refused, unanswered }

class _IsItYouState extends State<IsItYou> {
  Timer? _next;
  int _asked = 0;
  _Ask _state = _Ask.waits;

  @override
  void initState() {
    super.initState();
    _plan();
  }

  @override
  void dispose() {
    _next?.cancel();
    super.dispose();
  }

  void _plan() {
    _next?.cancel();
    if (_asked * IsItYou.pace.inSeconds >= IsItYou.patience.inSeconds) {
      setState(() => _state = _Ask.unanswered);
      return;
    }
    _asked++;
    _next = Timer(IsItYou.pace, () => unawaited(_look()));
  }

  Future<void> _look() async {
    TurnReply reply;
    try {
      reply = await widget.people.take(widget.person);
    } on Object catch (_) {
      reply = TurnReply.asks;
    }
    if (!mounted) return;
    switch (reply) {
      case TurnReply.open:
        await letIn(context, widget.people, widget.person);
      case TurnReply.asks:
        _plan();
      case TurnReply.refused:
        setState(() => _state = _Ask.refused);
      case TurnReply.gone:
        showCouchNotice(context, context.words.whoGone(widget.person.name));
        leavePage(context);
    }
  }

  void _again() {
    setState(() {
      _asked = 0;
      _state = _Ask.waits;
    });
    unawaited(_look());
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final name = widget.person.name;
    final now = widget.people.now;
    final waits = _state == _Ask.waits;
    final glow = AccountPortrait
        .tints[widget.person.place % AccountPortrait.tints.length];
    return Material(
      child: DecoratedBox(
        decoration: BoxDecoration(
          gradient: RadialGradient(
            center: const Alignment(.42, -.7),
            radius: 1.5,
            colors: [
              Color.lerp(Tones.of(context).canvas, glow.$2, .7)!,
              Tones.of(context).canvas,
            ],
          ),
        ),
        child: Center(
          child: SizedBox(
            width: 1100,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                personFace(widget.person, 176),
                gap(44),
                Semantics(
                  header: true,
                  child: text(
                    words.whoIsItYou(name),
                    64,
                    bold: true,
                    tracking: -1.4,
                    align: TextAlign.center,
                  ),
                ),
                gap(18),
                Semantics(
                  liveRegion: true,
                  child: Row(
                    mainAxisAlignment: MainAxisAlignment.center,
                    spacing: 16,
                    children: [
                      if (waits)
                        const WpGlyph(Icons.smartphone, size: 32, color: muted),
                      Flexible(
                        child: text(
                          switch (_state) {
                            _Ask.waits => words.whoSayYes,
                            _Ask.refused => words.whoRefused(name),
                            _Ask.unanswered => words.whoUnanswered(name),
                          },
                          CouchText.name,
                          color: muted,
                          align: TextAlign.center,
                        ),
                      ),
                    ],
                  ),
                ),
                gap(52),
                Row(
                  mainAxisAlignment: MainAxisAlignment.center,
                  spacing: 24,
                  children: [
                    CouchButton(
                      now == null || now.place == widget.person.place
                          ? words.whoSomeoneElse
                          : words.whoBackTo(now.name),
                      null,
                      () => Navigator.pop(context),
                      first: true,
                    ),
                    if (!waits) CouchButton(words.whoAskAgain, null, _again),
                  ],
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
