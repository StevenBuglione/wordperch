import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/voice_agents.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../owner_page.dart';
import '../voice/agent_choices.dart';
import '../wide/settings_ai.dart';
import '../wide/settings_sheet.dart';
import 'heading.dart';
import 'options.dart';
import 'pane.dart';
import 'phone_rows.dart';

class TalkSettings extends StatefulWidget {
  const TalkSettings(this.session, {super.key});
  final LibrarySession session;
  @override
  State<TalkSettings> createState() => _TalkSettingsState();
}

class _TalkSettingsState extends State<TalkSettings> {
  late final desk = VoiceDesk(
    widget.session.api,
    widget.session.reader.id,
    const VoiceAgents(agents: []),
  );
  VoiceAgents? offer;
  bool owner = false, busy = false;
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);

  @override
  void initState() {
    super.initState();
    unawaited(load(desk.refresh));
    unawaited(_owns());
  }

  Future<void> _owns() async {
    try {
      final yes = await widget.session.admin;
      if (mounted) setState(() => owner = yes);
    } on Object catch (_) {}
  }

  Future<void> load(Future<VoiceAgents> Function() work) async {
    if (busy) return;
    busy = true;
    try {
      final now = await work();
      if (mounted) {
        setState(() {
          offer = now;
          problemSaid = null;
        });
      }
    } on Object catch (e) {
      if (mounted) setState(() => problemSaid = (_) => humanError(e));
    } finally {
      busy = false;
    }
  }

  Future<void> choose({bool voices = false}) async {
    await openSettingsForm<void>(
      context,
      _AgentsPage(widget.session, desk, voices: voices),
    );
    if (mounted) setState(() => offer = desk.offer);
  }

  Future<void> setUp() async {
    await openPreference<void>(
      context,
      OwnerPage(widget.session.access, reader: true, initial: 'intelligence'),
      location: ReaderLocation.admin,
    );
    if (mounted) await load(desk.refresh);
  }

  Widget _phone(ReaderStrings w, VoiceAgents? offer) {
    if (offer == null) {
      return problem == null
          ? const SizedBox.shrink()
          : PhoneGroup([
              PhoneRow(
                w.talkTitle,
                value: w.commonTryAgain,
                disclosure: false,
                onTap: () => load(desk.refresh),
              ),
            ], footer: problem);
    }
    if (offer.agents.isEmpty) {
      return owner
          ? PhoneGroup([
              PhoneRow(w.talkSetUp, onTap: setUp),
            ], footer: w.talkSetUpNote)
          : const SizedBox.shrink();
    }
    if (SettingsPane.holds(context)) {
      return VoiceCard(
        offer: offer,
        turn: desk.switches ? (next) => load(() => desk.turn(on: next)) : null,
        choose: choose,
        problem: problem,
      );
    }
    final on = offer.off != true;
    final current = offer.current;
    final voice = current?.voices
        .where((voice) => voice.id == current.voice)
        .firstOrNull;
    return PhoneGroup([
      if (desk.switches)
        PhoneToggle(w.talkTitle, on, (next) => load(() => desk.turn(on: next))),
      if (on)
        PhoneRow(
          w.talkVoice,
          value: voice?.name_ ?? current?.name_ ?? w.talkChoose,
          subtitle: switch (offer.waiting) {
            final waiting? => w.talkAlsoTurnOn(waiting.name_),
            null => null,
          },
          onTap: choose,
        ),
    ], footer: problem ?? (on ? w.talkNote : w.talkOff));
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final offer = this.offer;
    if (displayOf(context).mobile) return _phone(w, offer);
    if (offer == null) {
      return OptionGroup(
        [
          PhoneRow(
            w.talkAgent,
            value: problem == null ? null : w.commonTryAgain,
            disclosure: false,
            onTap: problem == null ? null : () => load(desk.refresh),
          ),
        ],
        title: w.readerTalk,
        note: problem ?? w.talkNote,
      );
    }
    final setup = PhoneRow(w.talkSetUp, onTap: setUp);
    if (offer.agents.isEmpty) {
      return OptionGroup(
        [
          if (owner)
            setup
          else
            PhoneRow(
              w.talkAgent,
              value: w.settingsNoneAvailable,
              disclosure: false,
            ),
        ],
        title: w.readerTalk,
        note: owner ? w.talkSetUpNote : w.talkNoAgents,
      );
    }
    final on = offer.off != true;
    final current = offer.current;
    final voice = current?.voices
        .where((voice) => voice.id == current.voice)
        .firstOrNull;
    return OptionGroup(
      [
        if (desk.switches)
          PhoneToggle(
            w.talkTitle,
            on,
            (next) => load(() => desk.turn(on: next)),
          ),
        if (on && desk.switches)
          PhoneRow(
            w.talkAgent,
            value: current?.name_ ?? w.talkChoose,
            onTap: choose,
          ),
        if (on && current != null && current.voices.isNotEmpty)
          PhoneRow(
            w.talkVoice,
            value: voice?.name_ ?? w.talkChoose,
            onTap: () => choose(voices: true),
          ),
        if (owner && on) setup,
      ],
      title: w.readerTalk,
      note: problem ?? (on ? w.talkNote : w.talkOff),
    );
  }
}

class _AgentsPage extends StatelessWidget {
  const _AgentsPage(this.session, this.desk, {required this.voices});
  final bool voices;
  final LibrarySession session;
  final VoiceDesk desk;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final title = voices || displayOf(context).mobile
        ? w.talkVoice
        : w.talkAgent;
    final choices = AgentChoices(session, desk, voices: voices);
    if (displayOf(context).mobile) return PhoneSettingsPage(title, [choices]);
    return PreferencePage(
      title,
      SingleChildScrollView(padding: const EdgeInsets.all(16), child: choices),
    );
  }
}
