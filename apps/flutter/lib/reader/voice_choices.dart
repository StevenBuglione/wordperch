import 'package:material_ui/material_ui.dart';

import '../data/server_speech.dart';
import '../domain/server_voice.dart';
import '../kit.dart';
import '../speech/online.dart';
import '../speech/retired_voices.dart';
import '../speech/speaker.dart';
import '../ui/leave_page.dart';
import '../ui/menu_look.dart';
import '../ui/menu_mark.dart';
import '../ui/menu_note.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'listen_controller.dart';

class VoiceChoices extends StatefulWidget {
  const VoiceChoices(this.player, this.title, {super.key});
  final ListenController player;
  final String title;
  @override
  State<VoiceChoices> createState() => _VoicesState();
}

class _VoicesState extends State<VoiceChoices> {
  late final all = widget.player.speaker.voices().then(
    (voices) => offeredVoices(voices, chosen: widget.player.voice),
  );
  int example = 0;
  String? speaking;
  Retold? messageSaid;
  String? get message => messageSaid?.call(shownWords);
  late Future<List<ServerSpeaker>> speakers = widget.player.speech.speakers();
  final served =
      <String, Future<List<({String id, String name, String? language})>>>{};

  Future<void> agree(ServerSpeaker speaker, {required bool allowed}) async {
    final p = widget.player;
    if (!allowed && p.serverVoice?.speaker == speaker.id) p.chooseVoice(null);
    try {
      final now = await p.speech.agree(speaker, allowed: allowed);
      if (!mounted) return;
      setState(() {
        speakers = Future.value(now);
        messageSaid = null;
      });
    } on Object catch (e) {
      if (!mounted) return;
      setState(() {
        messageSaid = (_) => humanError(e);
        speakers = p.speech.speakers();
      });
    }
  }

  Widget server(ServerSpeaker speaker) {
    final w = context.words;
    final p = widget.player;
    final tv = displayOf(context).couch;
    Widget note(String line) =>
        text(line, tv ? 22 : 14, color: muted, phone: PhoneText.second);
    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 12, 4, 4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 4,
        children: [
          text(speaker.name, tv ? 26 : 16, bold: true, phone: PhoneText.body),
          note(w.listenServerSends(speaker.destination)),
          if (!speaker.allowed) ...[
            if (speaker.kept case final kept?) note(w.listenServerKept(kept)),
            if (speaker.paidBy == 'OWNER') note(w.listenServerPaidOwner),
            if (speaker.paidBy == 'READER') note(w.listenServerPaidReader),
            note(w.listenServerPrivate),
            if (p.speech.canAgree)
              TextButton(
                onPressed: () => agree(speaker, allowed: true),
                child: Text(w.listenServerAllow),
              )
            else if (speaker.notOnThisTv) ...[
              note(w.tvAiOff),
              note(w.tvAiOffHow),
            ] else
              note(w.listenServerElsewhere),
          ] else ...[
            Pending(
              served.putIfAbsent(speaker.id, () => p.speech.voices(speaker.id)),
              (items) => Column(
                children: [
                  if (items.isEmpty) note(w.listenServerNoVoices),
                  for (final v in items)
                    voice((
                      id: ServerVoice(speaker.id, v.id).stored,
                      name: v.name,
                      language: v.language ?? '',
                    )),
                ],
              ),
              failure: (_) => note(w.listenServerNoVoices),
            ),
            if (p.speech.canAgree)
              TextButton(
                onPressed: () => agree(speaker, allowed: false),
                child: Text(w.listenServerStop),
              ),
          ],
        ],
      ),
    );
  }

  Widget voice(SpeechVoice? option) {
    final w = context.words;
    final id = option?.id;
    final p = widget.player;
    final name = option?.name ?? w.listenVoicesDefault;
    final key = id ?? '';
    final active = speaking == key;
    final online = p.readsOnline(id);
    final about = [
      if (option != null && option.language.isNotEmpty) option.language,
      if (online) w.onlineMark,
    ].join(' · ');
    Future<void> select() async {
      if (online && await OnlineSpeech.voice() != OnlineAnswer.yes) return;
      if (!mounted) return;
      example++;
      p.chooseVoice(id);
      leavePage(context);
    }

    final preview = circle(
      active ? w.listenVoicesStop(name) : w.listenVoicesPreview(name),
      active ? Icons.stop_rounded : Icons.volume_up_outlined,
      () async {
        final turn = ++example;
        if (active) {
          p.silence();
          setState(() => speaking = null);
          return;
        }
        setState(() {
          messageSaid = null;
          speaking = key;
        });
        bool ok = false;
        try {
          final answer = online ? await p.r.mayReadOnline() : OnlineAnswer.yes;
          if (answer != OnlineAnswer.yes) {
            if (!mounted || turn != example) return;
            return setState(() {
              speaking = null;
              if (answer == OnlineAnswer.private) {
                messageSaid = (w) => w.listenServerPrivate;
              }
            });
          }
          final chosen = ServerVoice.parse(id);
          p.silence();
          p.forgetOnline();
          ok = chosen != null
              ? await p.sample(chosen)
              : await p.speaker.speak(
                  w.listenVoicesSample(widget.title),
                  p.rate,
                  id,
                  (_, _) {},
                );
        } on Object catch (_) {}
        if (mounted && turn == example) {
          setState(() {
            speaking = null;
            messageSaid = (w) =>
                ok || p.declinedOnline ? null : w.listenVoicesFailed;
          });
        }
      },
      size: displayOf(context).couch ? 70 : 44,
      flat: true,
    );
    final tv = displayOf(context).couch;
    final phone = displayOf(context).mobile;
    final tick = SizedBox.square(
      dimension: phone ? MenuLook.tick : 19,
      child: p.voice != id
          ? null
          : phone
          ? MenuMark(
              Icons.check,
              size: MenuLook.tick,
              color: Tones.of(context).secondary,
            )
          : const WpGlyph(Icons.check, size: 19),
    );
    return Row(
      children: [
        Expanded(
          child: Semantics(
            checked: p.voice == id,
            child: Press(
              name,
              select,
              Container(
                constraints: BoxConstraints(minHeight: phone ? 44 : 74),
                padding: phone
                    ? const EdgeInsets.fromLTRB(MenuLook.bare, 6, 4, 6)
                    : const EdgeInsets.fromLTRB(8, 6, 4, 6),
                child: Row(
                  spacing: 8,
                  children: [
                    if (!phone) tick,
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          text(
                            name,
                            phone ? MenuLook.words : 26,
                            tracking: phone ? -.25 : 0,
                          ),
                          if (about.isNotEmpty)
                            text(
                              about,
                              phone ? MenuLook.small : 22,
                              color: muted,
                            ),
                        ],
                      ),
                    ),
                    if (phone) tick,
                  ],
                ),
              ),
              first: tv && option == null,
              radius: 14,
            ),
          ),
        ),
        preview,
      ],
    );
  }

  @override
  Widget build(BuildContext context) => Column(
    children: [
      if (message case final trouble?)
        displayOf(context).mobile
            ? MenuNote(trouble)
            : text(trouble, 16, color: muted),
      FutureBuilder(
        future: speakers,
        builder: (_, found) => Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (final speaker in found.data ?? const <ServerSpeaker>[])
              server(speaker),
            if (found.data?.isNotEmpty == true)
              Padding(
                padding: const EdgeInsets.fromLTRB(8, 12, 4, 4),
                child: text(
                  context.words.listenVoicesDevice,
                  displayOf(context).couch ? 26 : 16,
                  bold: true,
                  phone: PhoneText.body,
                ),
              ),
          ],
        ),
      ),
      voice(null),
      Pending(
        all,
        (items) => Column(children: [for (final v in items) voice(v)]),
      ),
    ],
  );
}
