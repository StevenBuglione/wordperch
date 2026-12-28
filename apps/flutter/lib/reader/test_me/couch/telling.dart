import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../speech/dictation.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/couch/field.dart';
import '../../front/couch/look.dart';
import '../../i18n/language.dart';
import '../plan.dart';
import '../run.dart';
import '../staged.dart';
import '../told.dart';
import '../words.dart';

class CouchTelling extends StatefulWidget {
  const CouchTelling(
    this.run,
    this.reading, {
    required this.changed,
    this.speech,
    super.key,
  });
  final TestRun run;
  final ScrollController reading;
  final VoidCallback changed;
  final Dictation? speech;

  @override
  State<CouchTelling> createState() => CouchTellingState();
}

class CouchTellingState extends State<CouchTelling> {
  late final _speech = widget.speech ?? Dictation();
  late final turn = widget.run.turn;
  final _input = TextEditingController();
  final _field = FocusNode(debugLabel: 'Own words');
  bool _hears = false, _listening = false, _missed = false;
  bool _board = false;
  bool writing = false;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  Future<void> _look() async {
    final able = await _speech.available();
    if (mounted && able) setState(() => _hears = true);
  }

  @override
  void dispose() {
    if (_listening) _speech.cancel();
    _input.dispose();
    _field.dispose();
    super.dispose();
  }

  void _write({bool board = false}) {
    setState(() {
      writing = true;
      _board = board;
    });
    widget.changed();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _field.requestFocus();
    });
  }

  void back() {
    setState(() => writing = _board = false);
    widget.changed();
  }

  void _send(String words) {
    writing = false;
    widget.run.tell(words);
  }

  Future<void> _hear() async {
    if (_listening) return;
    setState(() {
      _listening = true;
      _missed = false;
    });
    final said = (await _speech.listen())?.trim() ?? '';
    if (!mounted) return;
    setState(() {
      _listening = false;
      _missed = said.isEmpty;
    });
    if (said.isNotEmpty) _send(said);
  }

  @override
  Widget build(BuildContext context) {
    const sizes = LineSizes.couch;
    final safe = MediaQuery.paddingOf(context);
    return Padding(
      padding: EdgeInsets.fromLTRB(
        math.max(sizes.edge, safe.left),
        safe.top + sizes.head,
        math.max(sizes.edge, safe.right),
        safe.bottom + (turn.settled ? sizes.foot : 0),
      ),
      child: Align(
        alignment: AlignmentDirectional.centerStart,
        child: switch (turn.telling) {
          TellingStep.asks => _asking(context),
          TellingStep.reads => ReadingWords(turn.said),
          _ => StagedScroll(
            widget.reading,
            children: [ToldWords(turn, widget.run.round)],
          ),
        },
      ),
    );
  }

  Widget _asking(BuildContext context) {
    final words = context.words;
    final note = _listening
        ? words.composerListening
        : _missed
        ? words.testMeMissed
        : null;
    return ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 1360),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          Flexible(
            child: SingleChildScrollView(
              child: Semantics(
                header: true,
                child: Text(
                  TestWords(words).ask(turn.question),
                  style: type(
                    80,
                    weight: FontWeight.w700,
                    color: Tones.of(context).ink,
                    tracking: -2.4,
                    height: 1.08,
                    optical: true,
                  ),
                ),
              ),
            ),
          ),
          SizedBox(height: writing ? 104 : 56),
          if (writing) ..._writing(words) else _ways(words),
          if (note != null)
            Padding(
              padding: const EdgeInsets.only(top: 34),
              child: Semantics(
                liveRegion: true,
                child: text(
                  note,
                  CouchSize.body,
                  color: Tones.of(context).secondary,
                ),
              ),
            ),
        ],
      ),
    );
  }

  Widget _ways(ReaderStrings words) => Wrap(
    spacing: 20,
    runSpacing: 20,
    children: [
      if (_hears)
        CouchButton(
          key: const ValueKey('say'),
          words.testMeSay,
          Icons.mic_none_rounded,
          () => unawaited(_hear()),
        ),
      CouchButton(
        key: const ValueKey('see'),
        words.testMeSee,
        null,
        () => _send(''),
        first: true,
      ),
      CouchButton(
        key: const ValueKey('write'),
        words.couchTypeOnPhone,
        Icons.smartphone,
        _write,
      ),
    ],
  );

  List<Widget> _writing(ReaderStrings words) => [
    CouchField(
      _input,
      _field,
      hint: words.testMeHint,
      icon: Icons.smartphone,
      keyboard: _board ? TextInputType.text : TextInputType.none,
      submit: _send,
      key: ValueKey(_board),
    ),
    const SizedBox(height: 24),
    text(words.couchTypeHow, CouchSize.note, color: muted, height: 1.4),
    if (!_board) ...[
      const SizedBox(height: 24),
      CouchButton(
        words.couchTypeOnTv,
        Icons.keyboard_outlined,
        () => _write(board: true),
      ),
    ],
  ];
}
