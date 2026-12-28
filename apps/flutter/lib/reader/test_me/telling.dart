import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../speech/speech_input.dart';
import '../../ui/catch_up/runs_on.dart';
import '../../ui/haptics.dart';
import '../../ui/test_me/flight.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'buttons.dart';
import 'plan.dart';
import 'run.dart';
import 'staged.dart';
import 'told.dart';
import 'words.dart';

enum _Way { choosing, hearing, writing }

class TellingScene extends StatefulWidget {
  const TellingScene(this.run, this.reading, {super.key});
  final TestRun run;
  final ScrollController reading;

  @override
  State<TellingScene> createState() => _TellingSceneState();
}

class _TellingSceneState extends State<TellingScene> {
  final _speech = SpeechInput();
  final _input = TextEditingController();
  final _field = FocusNode(debugLabel: 'Own words');
  String _kept = '';
  _Way _way = _Way.choosing;
  bool _hears = false, _missed = false;

  TestRun get run => widget.run;
  late final TestTurn turn = widget.run.turn;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
    unawaited(_recall());
  }

  Future<void> _recall() async {
    final left = await run.leftUnsent();
    if (!mounted) return;
    if (left != null && _input.text.isEmpty) {
      _input.text = left;
      if (_way != _Way.hearing) setState(() => _way = _Way.writing);
    }
    _kept = left ?? '';
    _input.addListener(_wrote);
    _wrote();
  }

  void _wrote() {
    if (_input.text == _kept || run.turn != turn) return;
    _kept = _input.text;
    run.wrote(_kept);
  }

  Future<void> _look() async {
    final able = await _speech.available();
    if (!mounted) return;
    setState(() {
      _hears = able;
      if (!able && _way == _Way.choosing) _way = _Way.writing;
    });
  }

  @override
  void dispose() {
    _speech.dispose();
    _input.dispose();
    _field.dispose();
    super.dispose();
  }

  Future<void> _hear() async {
    Haptics.press();
    _field.unfocus();
    setState(() {
      _way = _Way.hearing;
      _missed = false;
    });
    await _speech.start(() => unawaited(_heard()));
    if (mounted && _way == _Way.hearing) await _heard();
  }

  Future<void> _heard() async {
    if (_way != _Way.hearing) return;
    final said = (await _speech.finish()).trim();
    if (!mounted || _way != _Way.hearing) return;
    setState(() {
      _missed = said.isEmpty && _input.text.isEmpty;
      if (said.isNotEmpty) _input.text = '${_input.text} $said'.trim();
      _way = _input.text.isEmpty ? _Way.choosing : _Way.writing;
    });
  }

  void _write() {
    _speech.cancel();
    setState(() => _way = _Way.writing);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _field.requestFocus();
    });
  }

  void _send(String words) {
    _speech.cancel();
    _field.unfocus();
    run.tell(words);
  }

  @override
  Widget build(BuildContext context) {
    final sizes = LineSizes.of(context);
    final safe = MediaQuery.paddingOf(context);
    final edge = math.max(sizes.edge, safe.left);
    final asks = turn.telling == TellingStep.asks;
    final foot = _foot(context);
    return Stack(
      fit: StackFit.expand,
      children: [
        _page(context, sizes, safe, edge, asks: asks),
        if (foot != null)
          Positioned(
            left: edge,
            right: edge,
            bottom:
                16 +
                math.max(safe.bottom, MediaQuery.viewInsetsOf(context).bottom),
            child: Center(child: foot),
          ),
      ],
    );
  }

  Widget _page(
    BuildContext context,
    LineSizes sizes,
    EdgeInsets safe,
    double edge, {
    required bool asks,
  }) => Padding(
    padding: EdgeInsets.fromLTRB(
      edge,
      safe.top + sizes.head,
      math.max(sizes.edge, safe.right),
      math.max(safe.bottom, MediaQuery.viewInsetsOf(context).bottom) +
          (asks || turn.settled ? sizes.foot : 0),
    ),
    child: AnimatedSwitcher(
      duration: motion(context, 320),
      layoutBuilder: (now, before) =>
          Stack(fit: StackFit.expand, children: [...before, ?now]),
      child: switch (turn.telling) {
        TellingStep.asks || TellingStep.reads => _asking(context, sizes),
        _ => StagedScroll(
          widget.reading,
          key: const ValueKey('told'),
          children: [ToldWords(turn, run.round)],
        ),
      },
    ),
  );

  Widget _asking(BuildContext context, LineSizes sizes) {
    final words = context.words, ink = Tones.of(context).ink;
    final reads = turn.telling == TellingStep.reads;
    return Column(
      key: const ValueKey('asking'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Expanded(
          child: RunsOn(
            child: LayoutBuilder(
              builder: (context, room) => SingleChildScrollView(
                reverse: _way == _Way.writing && _field.hasFocus,
                child: ConstrainedBox(
                  constraints: BoxConstraints(
                    minHeight: room.maxHeight,
                    minWidth: room.maxWidth,
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Semantics(
                        header: true,
                        child: Text(
                          TestWords(words).ask(turn.question),
                          textScaler: LinePlan.headingScale(context),
                          style: type(
                            28,
                            weight: FontWeight.w700,
                            color: ink,
                            tracking: -.8,
                            height: 1.16,
                            optical: true,
                          ),
                        ),
                      ),
                      const SizedBox(height: 24),
                      if (reads)
                        ReadingWords(turn.said)
                      else if (_way == _Way.writing)
                        _written(context, ink),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
        if (!reads && _way != _Way.writing) ...[
          Center(child: _microphone(context)),
          const SizedBox(height: 26),
        ],
      ],
    );
  }

  Widget _written(BuildContext context, Color ink) => TextField(
    controller: _input,
    focusNode: _field,
    minLines: 1,
    maxLines: null,
    maxLength: TestRun.longest,
    textCapitalization: TextCapitalization.sentences,
    cursorColor: ink,
    keyboardAppearance: Tones.of(context).isDark
        ? Brightness.dark
        : Brightness.light,
    style: LineFlight.large(28, ink),
    buildCounter:
        (_, {required currentLength, required isFocused, maxLength}) => null,
    decoration: InputDecoration.collapsed(
      hintText: context.words.testMeHint,
      hintStyle: LineFlight.large(28, ink.withValues(alpha: .5)),
    ),
  );

  Widget _microphone(BuildContext context) {
    final words = context.words, tones = Tones.of(context);
    final hearing = _way == _Way.hearing;
    final note = hearing
        ? words.testMeListens
        : _missed
        ? words.testMeMissed
        : words.testMeSay;
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Press(
          hearing ? words.testMeListens : words.testMeSay,
          hearing ? () => unawaited(_heard()) : () => unawaited(_hear()),
          SizedBox.square(
            dimension: 176,
            child: ValueListenableBuilder(
              valueListenable: _speech.level,
              builder: (context, level, mark) => Stack(
                alignment: Alignment.center,
                children: [
                  for (final (i, far) in const [1.0, .55].indexed)
                    AnimatedContainer(
                      duration: motion(context, 320 + 120 * i),
                      curve: curve,
                      width: 104 + (hearing ? 72 * far * (.4 + level) : 0),
                      height: 104 + (hearing ? 72 * far * (.4 + level) : 0),
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        color: tones.ink.withValues(alpha: .12),
                      ),
                    ),
                  mark!,
                ],
              ),
              child: Container(
                width: 104,
                height: 104,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: tones.ink,
                ),
                child: Center(
                  child: WpGlyph(
                    hearing ? Icons.stop_rounded : Icons.mic_none_rounded,
                    size: 40,
                    color: tones.canvas,
                  ),
                ),
              ),
            ),
          ),
          feel: true,
        ),
        const SizedBox(height: 4),
        Semantics(
          liveRegion: true,
          child: Text(
            note,
            textAlign: TextAlign.center,
            style: type(17, color: tones.ink, tracking: -.3),
          ),
        ),
      ],
    );
  }

  Widget? _foot(BuildContext context) {
    final words = context.words;
    if (turn.telling != TellingStep.asks || _way == _Way.hearing) return null;
    if (_way == _Way.choosing) {
      return Wrap(
        alignment: WrapAlignment.center,
        spacing: 10,
        runSpacing: 10,
        children: [
          TestButton(words.composerTypeInstead, _write),
          TestButton(words.testMeSee, () => _send('')),
        ],
      );
    }
    return ValueListenableBuilder(
      valueListenable: _input,
      builder: (context, value, _) {
        final said = value.text.trim();
        return Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 10,
          children: [
            if (_hears)
              Press(
                words.testMeSay,
                () => unawaited(_hear()),
                Container(
                  width: 50,
                  height: 50,
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    color: Tones.of(context).ink.withValues(alpha: .12),
                  ),
                  child: Center(
                    child: WpGlyph(
                      Icons.mic_none_rounded,
                      size: 22,
                      color: Tones.of(context).ink,
                    ),
                  ),
                ),
                feel: true,
              ),
            Flexible(
              child: said.isEmpty || !turn.question.judged
                  ? TestButton(
                      words.testMeSee,
                      () => _send(said),
                      strong: said.isNotEmpty,
                    )
                  : TestButton(
                      words.voiceCheck,
                      () => _send(said),
                      strong: true,
                    ),
            ),
          ],
        );
      },
    );
  }
}
