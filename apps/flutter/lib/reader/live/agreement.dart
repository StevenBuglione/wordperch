import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/voice_agents.dart';
import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../admin/owner_voices.dart';
import '../components.dart';
import '../devices/approval_prompt.dart' show PasswordCheck;
import '../i18n/language.dart';
import '../intelligence/account_question.dart';
import '../market/sign_in_after.dart';
import '../password_field.dart';
import '../phone_sign_in.dart';
import 'talk.dart';

class LiveAction extends StatelessWidget {
  const LiveAction(this.label, this.run, {super.key});
  final String label;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Press(
      label,
      run,
      Container(
        constraints: const BoxConstraints(minHeight: 54),
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: tone.ink,
          borderRadius: BorderRadius.circular(27),
        ),
        child: text(
          label,
          18,
          weight: FontWeight.w600,
          color: tone == Tones.paper ? Colors.white : const Color(0xff101012),
        ),
      ),
      grow: false,
    );
  }
}

class LiveAgreement extends StatefulWidget {
  const LiveAgreement(this.talk, this.agent, this.done, {super.key});
  final LiveTalk talk;
  final VoiceAgentInfo agent;
  final VoidCallback done;

  @override
  State<LiveAgreement> createState() => _LiveAgreementState();
}

class _LiveAgreementState extends State<LiveAgreement> {
  late final VoiceDesk desk = widget.talk.voices!;
  late OwnerVoice? voice = widget.agent.turnOn;
  AiSignIn? asked;
  final typed = TextEditingController();
  Completer<bool>? entering;
  PasswordCheck? check;
  bool busy = false, checking = false, shown = false;
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);

  @override
  void initState() {
    super.initState();
    if (voice == null) unawaited(_attempt(_ask));
  }

  Future<void> _attempt(Future<void> Function() work) async {
    if (busy) return;
    setState(() {
      busy = true;
      problemSaid = null;
    });
    try {
      await work();
    } on Object catch (error) {
      problemSaid = (_) => humanError(error);
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> _agree(OwnerVoice shown) async {
    final done = await turnOnOwnerVoice(context.words, desk, shown, _password);
    if (!mounted) return;
    if (done.on) {
      voice = null;
      return _ask();
    }
    problemSaid = done.problem;
    final now = await desk.refresh();
    voice =
        now.agents.where((agent) => agent.id == shown.id).firstOrNull?.turnOn ??
        shown;
  }

  Future<bool> _password(PasswordCheck accepts) {
    if (!mounted) return Future.value(false);
    final asking = Completer<bool>();
    setState(() {
      entering = asking;
      check = accepts;
    });
    return asking.future;
  }

  Future<void> _entered() async {
    if (typed.text.isEmpty || checking || entering == null) return;
    setState(() {
      checking = true;
      problemSaid = null;
    });
    Retold? refusal;
    try {
      refusal = await check!(typed.text);
    } on Object catch (error) {
      refusal = (_) => humanError(error);
    }
    if (!mounted) return;
    setState(() {
      checking = false;
      problemSaid = refusal;
      if (refusal != null) return;
      typed.clear();
      entering?.complete(true);
      entering = null;
    });
  }

  @override
  void dispose() {
    entering?.complete(false);
    typed.dispose();
    super.dispose();
  }

  Future<void> _ask() async {
    final found = await AiSignIn.find(desk.api, widget.agent.id);
    if (!mounted) return;
    if (found != null && found.account.asks) {
      asked = found;
    } else {
      await _finish();
    }
  }

  Future<void> _finish() async {
    final now = await desk.refresh();
    final ready = now.ready
        .where((agent) => agent.id == widget.agent.id)
        .firstOrNull;
    if (!mounted) return;
    if (ready != null) {
      final choice = widget.talk.choice?..want(ready, ready.voice);
      await choice?.save();
    }
    if (mounted) widget.done();
  }

  List<Widget> _points(OwnerVoice voice) => [
    _title(context.words.adminOwnerVoiceTitle(voice.name_)),
    for (final point in voice.points) ...[
      gap(16),
      BesideGlass(text(point, 17, height: 1.36)),
    ],
  ];

  List<Widget> _question(AiSignIn asked) => [
    _title(
      context.words.connectQuestionTitle(
        asked.account.question?.vendor ?? asked.account.label,
      ),
    ),
    gap(10),
    BesideGlass(
      AccountQuestion(
        asked.accounts,
        asked.account,
        () => unawaited(_attempt(_finish)),
      ),
    ),
  ];

  List<Widget> _entry(BuildContext context) => [
    _title(context.words.adminDoorPasswordTitle),
    gap(18),
    GlassSurface(
      radius: 27,
      child: Material(
        type: MaterialType.transparency,
        child: TextField(
          controller: typed,
          autofocus: true,
          readOnly: checking,
          obscureText: !shown,
          autocorrect: false,
          enableSuggestions: false,
          enableIMEPersonalizedLearning: false,
          keyboardType: TextInputType.visiblePassword,
          textInputAction: TextInputAction.go,
          onSubmitted: (_) => unawaited(_entered()),
          style: type(18, color: Tones.of(context).ink),
          cursorColor: Tones.of(context).accent,
          decoration: phoneCredential(context, context.words.settingsPassword)
              .copyWith(
                suffixIcon: PasswordEye(
                  shown: shown,
                  onTap: () => setState(() => shown = !shown),
                ),
              ),
        ),
      ),
    ),
  ];

  Widget _title(String words) => Semantics(
    header: true,
    child: BesideGlass(text(words, 26, weight: FontWeight.w700, tracking: -.6)),
  );

  @override
  Widget build(BuildContext context) => Column(
    children: [
      Expanded(
        child: ListView(
          padding: const EdgeInsets.fromLTRB(24, 8, 24, 20),
          children: [
            if (entering != null)
              ..._entry(context)
            else if (voice case final voice?)
              ..._points(voice)
            else if (asked case final asked?)
              ..._question(asked),
            if (problem case final words?)
              Padding(
                padding: const EdgeInsets.only(top: 18),
                child: Semantics(
                  liveRegion: true,
                  child: text(words, 16, color: Tones.of(context).notice),
                ),
              ),
          ],
        ),
      ),
      if (entering != null)
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 24),
          child: LiveAction(
            context.words.adminDoorContinue,
            () => unawaited(_entered()),
          ),
        )
      else if (busy)
        const SizedBox(
          height: 54,
          child: Center(
            child: SizedBox.square(
              dimension: 22,
              child: CircularProgressIndicator(strokeWidth: 2),
            ),
          ),
        )
      else if (voice case final voice?)
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 24),
          child: LiveAction(
            context.words.connectTermsAgree,
            () => unawaited(_attempt(() => _agree(voice))),
          ),
        ),
      gap(8),
    ],
  );
}
