import 'dart:async';

import 'package:flutter/foundation.dart' show SynchronousFuture;
import 'package:material_ui/material_ui.dart';

import '../../approval/provider_mark.dart';
import '../../data/ai_accounts.dart';
import '../../data/voice_agents.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/leave_page.dart';
import '../../ui/wp_glyph.dart';
import '../admin/owner_voices.dart';
import '../admin/provider_review.dart';
import '../components.dart';
import '../devices/approval_prompt.dart';
import '../i18n/language.dart';
import '../intelligence/account_question.dart';
import '../intelligence/sign_in.dart';
import '../library_session.dart';
import '../settings/options.dart';
import '../settings/phone_rows.dart';
import 'call_sound.dart';
import 'sampler.dart';
import 'scope.dart';
import 'voice_picker.dart';

Future<bool> chooseAgent(
  BuildContext context,
  LibrarySession session,
  VoiceDesk desk,
) async =>
    await showPanel<bool>(
      context,
      AgentChoices(session, desk, talking: true),
    ) ??
    false;

class AgentChoices extends StatefulWidget {
  const AgentChoices(
    this.session,
    this.desk, {
    this.talking = false,
    this.voices = false,
    this.changed,
    super.key,
  });
  final LibrarySession session;
  final VoiceDesk desk;
  final bool talking, voices;
  final VoidCallback? changed;
  @override
  State<AgentChoices> createState() => _AgentsState();
}

class _AgentsState extends State<AgentChoices> {
  late Future<VoiceAgents> found = widget.desk.refresh();
  final picked = <String, String?>{};
  String? shown;
  Retold? messageSaid;
  String? get message => messageSaid?.call(shownWords);
  bool busy = false;
  Future<void> _kept = Future.value();
  late final sampler = VoiceSampler(widget.desk, () => voiceAudio(context));

  @override
  void dispose() {
    sampler.dispose();
    super.dispose();
  }

  Future<void> attempt(Future<VoiceAgents?> Function() work) async {
    if (busy) return;
    setState(() {
      busy = true;
      messageSaid = null;
    });
    try {
      final now = await work();
      if (!mounted) return;
      if (now != null) {
        setState(() {
          found = Future.value(now);
        });
      }
      widget.changed?.call();
    } on Object catch (e) {
      if (!mounted) return;
      setState(() {
        messageSaid = (_) => humanError(e);
        found = widget.desk.refresh();
      });
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> use(VoiceAgentInfo agent, {bool talk = false}) =>
      attempt(() async {
        if (talk) sampler.stop();
        final now = await widget.desk.change(
          agent,
          allowed: true,
          voice: voiceOf(agent),
        );
        Haptics.set();
        shown = agent.id;
        if (talk && mounted) {
          leavePage(context, true);
          return null;
        }
        return now;
      });

  Future<void> keep(VoiceAgentInfo agent) async {
    final (desk, before) = (widget.desk, _kept);
    final done = Completer<void>();
    _kept = done.future;
    await before;
    final voice = voiceOf(agent);
    try {
      final saved = desk.offer.current;
      if (saved?.id == agent.id && saved?.voice == voice) return;
      final now = await desk.change(agent, allowed: true, voice: voice);
      if (!mounted) return;
      setState(() {
        shown = agent.id;
        messageSaid = null;
        found = SynchronousFuture(now);
      });
      widget.changed?.call();
    } on Object catch (e) {
      if (mounted) setState(() => messageSaid = (_) => humanError(e));
    } finally {
      done.complete();
    }
  }

  Future<VoiceAgents> settle(VoiceAgentInfo agent) async {
    final now = await widget.desk.refresh();
    for (final ready in now.ready) {
      if (ready.id != agent.id) continue;
      shown = ready.id;
      if (ready.allowed != false) {
        return widget.desk.change(ready, allowed: true, voice: ready.voice);
      }
    }
    return now;
  }

  Future<void> answer(VoiceAgentInfo agent) => attempt(() async {
    await finishVoiceAccount(context, widget.session.api, agent.id);
    return settle(agent);
  });

  Future<void> turnOn(VoiceAgentInfo agent, OwnerVoice voice) async {
    final w = context.words;
    final agreed = await reviewProvider(
      context,
      (w) => w.adminOwnerVoiceTitle(voice.name_),
      voice.points,
      (w) => w.connectTermsAgree,
    );
    if (!agreed || !mounted) return;
    var on = false;
    await attempt(() async {
      final done = await turnOnOwnerVoice(
        w,
        widget.desk,
        voice,
        (check) async => mounted && await adminPassword(context, check),
      );
      on = done.on;
      messageSaid = done.problem;
      return widget.desk.refresh();
    });
    if (on && mounted) await answer(agent);
  }

  Future<void> connect(VoiceAgentInfo agent) => attempt(() async {
    final reader = widget.session.reader;
    final remote = AiAccounts(widget.session.api, reader.id);
    final account = (await remote.list()).find(agent.account ?? '');
    if (!mounted) return null;
    if (account == null || !account.canStart) {
      messageSaid = (w) => w.talkAccountMissing;
      return null;
    }
    if (!await connectAccount(context, remote, account, reader.name)) {
      return null;
    }
    return settle(agent);
  });

  String? voiceOf(VoiceAgentInfo agent) =>
      picked.containsKey(agent.id) ? picked[agent.id] : agent.voice;

  VoidCallback? tap(VoiceAgentInfo agent) {
    if (agent.turnOn case final voice?) return () => turnOn(agent, voice);
    if (agent.question == true) return () => answer(agent);
    if (agent.connectable) return () => connect(agent);
    if (agent.problem != null) return null;
    return () {
      sampler.stop();
      if (agent.allowed == false) {
        setState(() => shown = agent.id);
      } else {
        unawaited(use(agent));
      }
    };
  }

  Widget group(List<Widget> rows, {String? title, String? note}) =>
      displayOf(context).mobile
      ? PhoneGroup(rows, title: title, footer: note, elevated: widget.talking)
      : OptionGroup(rows, title: title, note: note);

  String? company(VoiceAgentInfo agent) => switch (agent.provider) {
    null => context.words.talkThisServer,
    final from => from == agent.name_ ? null : from,
  };

  String withheld(ReaderStrings w, VoiceAgentInfo agent) {
    final reason = agent.reason;
    if (reason == null) return w.studyVoiceAccountDenied(agent.name_);
    if (w.asWritten) return reason;
    return switch (agent.problem) {
      VoiceProblem.off => w.aiToldVoiceOff,
      VoiceProblem.unavailable => w.aiToldVoiceUnavailable,
      VoiceProblem.signedOut => w.talkNeedsAccount(
        agent.provider ?? agent.name_,
      ),
      _ => reason,
    };
  }

  Widget line(VoiceAgentInfo agent, {required bool chosen}) {
    final w = context.words;
    final step = agent.turnOn != null
        ? w.adminTurnOn
        : agent.question == true
        ? w.talkAnswer
        : agent.connectable
        ? w.optionsAiConnectButton
        : null;
    return PhoneRow(
      agent.name_,
      subtitle: agent.turnOn != null
          ? w.talkTurnOnNote
          : agent.question == true
          ? w.connectQuestionTitle(agent.provider ?? agent.name_)
          : agent.connectable
          ? w.talkNeedsAccount(agent.provider ?? agent.name_)
          : agent.problem != null
          ? withheld(w, agent)
          : agent.allowed == false
          ? w.talkNeedsConsent(agent.destination)
          : company(agent),
      leading: AgentTile(agent),
      disclosure: false,
      selected: chosen,
      trailing: step == null
          ? PhoneCheck(chosen)
          : text(step, PhoneType.row, color: Tones.of(context).accent),
      onTap: tap(agent),
    );
  }

  Widget voices(VoiceAgentInfo agent) {
    final asks = agent.allowed == false;
    return ValueListenableBuilder(
      valueListenable: CallSound.busy,
      builder: (context, calling, _) => VoicePicker(
        agent,
        asks ? voiceOf(agent) : agent.voice,
        key: ValueKey(agent.id),
        sampler: agent.samples == true && !asks && !calling ? sampler : null,
        browse: (id) => picked[agent.id] = id,
        use: asks ? null : () => unawaited(keep(agent)),
      ),
    );
  }

  List<Widget> details(VoiceAgentInfo agent) {
    final w = context.words;
    final asks = agent.allowed == false;
    final sounds = agent.voices.isNotEmpty && agent.samples == true;
    final notes = [
      if (agent.voices.length > 1 && agent.samples != true)
        w.voicePickSwipeOnly,
      if (sounds && asks) w.voicePickFirst(agent.name_),
      if (sounds && !asks)
        CallSound.busy.value ? w.voicePickAfterCall : w.voicePickSwipe,
      if (sounds && !asks && agent.paidBy == PluginPayer.reader)
        w.voicePickPlan,
      if (widget.talking)
        w.voiceGoes(agent.destination)
      else
        w.talkSends(agent.destination),
      if (agent.answeredBy case final who?) w.talkAnsweredBy(who),
      if (agent.kept case final kept?) w.voiceKept(kept),
      if (agent.paidBy == PluginPayer.owner) w.listenServerPaidOwner,
      if (agent.paidBy == PluginPayer.reader && asks) w.voicePaidReader,
      w.voiceNeverKept,
      if (agent.actions.contains('note'))
        w.voiceActions
      else if (agent.actions.contains('bookmark'))
        w.voiceBookmarks,
    ];
    return [
      if (agent.voices.isNotEmpty) voices(agent),
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: 20),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 6,
          children: [
            for (final note in notes)
              text(note, PhoneType.note, color: muted, height: 1.3),
          ],
        ),
      ),
      if (asks || widget.talking) ...[
        gap(20),
        action(
          !asks
              ? w.voiceUse(agent.name_)
              : widget.talking
              ? w.voiceAllow
              : w.talkAllow,
          Icons.graphic_eq,
          () => use(agent, talk: widget.talking),
          primary: true,
        ),
        if (asks && sounds && widget.talking)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: TextButton(
              onPressed: () => use(agent),
              child: Text(w.voicePickAllowOnly),
            ),
          ),
      ],
      if (agent.allowed == true && !widget.voices) ...[
        gap(widget.talking ? 8 : 24),
        group([
          PhoneRow(
            w.voiceStopSending(agent.destination),
            disclosure: false,
            tint: Theme.of(context).colorScheme.error,
            onTap: () =>
                attempt(() => widget.desk.change(agent, allowed: false)),
          ),
        ]),
      ],
    ];
  }

  Widget offered(VoiceAgents offer) {
    final w = context.words;
    final current = offer.current;
    VoiceAgentInfo? open = current;
    for (final agent in offer.ready) {
      if (agent.id == shown) open = agent;
    }
    final single = widget.talking && offer.agents.length == 1;
    return AbsorbPointer(
      absorbing: busy,
      child: AnimatedOpacity(
        opacity: busy ? .6 : 1,
        duration: motion(context, 160),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (single && open != null)
              Padding(
                padding: const EdgeInsets.only(bottom: 16),
                child: text(open.name_, 18, bold: true, phone: PhoneText.body),
              )
            else if (!widget.voices)
              group([
                for (final agent in offer.agents)
                  line(agent, chosen: agent.id == (open?.id ?? current?.id)),
              ], title: w.talkService),
            if (open != null) ...details(open),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      if (widget.talking) ...[
        Semantics(
          header: true,
          child: text(
            context.words.voiceOptions,
            23,
            tracking: -.6,
            bold: true,
            phone: PhoneText.heading,
          ),
        ),
        gap(16),
      ],
      if (message case final words?)
        Padding(
          padding: const EdgeInsets.fromLTRB(20, 0, 20, 16),
          child: Semantics(liveRegion: true, child: text(words, 15)),
        ),
      Pending(
        found,
        offered,
        retry: () => setState(() => found = widget.desk.refresh()),
      ),
    ],
  );
}

class AgentTile extends StatelessWidget {
  const AgentTile(this.agent, {super.key});
  final VoiceAgentInfo agent;
  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final mark = ProviderMark.of(agent.account);
    return ExcludeSemantics(
      child: Container(
        width: 30,
        height: 30,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: tone == Tones.paper
              ? const Color(0xfff1f1f4)
              : const Color(0xff3a3a3d),
          borderRadius: BorderRadius.circular(8),
        ),
        child: mark == null
            ? WpGlyph(Icons.graphic_eq, size: 18, color: tone.ink)
            : DefaultTextStyle.merge(
                style: TextStyle(color: tone.ink),
                child: mark.glyph(18, tinted: true),
              ),
      ),
    );
  }
}
