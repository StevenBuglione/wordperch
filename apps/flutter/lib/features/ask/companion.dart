import '../../ui/wp_glyph.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../kit.dart';
import '../../presets.dart';
import '../library/covers.dart';
import '../../books.dart';

import 'conversations.dart';

/// Simulates the phone boundary. Only the exact previewed question can cross it.
class RemoteSession {
  String _draft = '';
  String? _preview;
  bool connected = false;
  String get draft => _draft;
  set draft(String value) {
    if (_draft != value) _preview = null;
    _draft = value;
  }

  String? get preview => _preview;
  void review() {
    if (connected && draft.trim().isNotEmpty) _preview = draft.trim();
  }

  String? consume() {
    if (!connected || _preview == null || draft.trim() != _preview) return null;
    final result = _preview;
    clear();
    return result;
  }

  void clear() {
    _draft = '';
    _preview = null;
  }

  void disconnect() {
    connected = false;
    clear();
  }
}

enum RemoteView { invite, connected, consent, compose, confirm, passage, study }

class Companion extends StatefulWidget {
  const Companion(this.d, this.start, {super.key});
  final Display d;
  final RemoteView start;
  @override
  State<Companion> createState() => _Companion();
}

class _Companion extends State<Companion> {
  late final nav = context.read<AppNavigation>();
  late final store = context.read<Conversations>();
  final remote = RemoteSession();
  final draft = TextEditingController();
  late RemoteView view = widget.start;
  @override
  void initState() {
    super.initState();
    remote.connected = ![RemoteView.invite, RemoteView.consent].contains(view);
    if (view == RemoteView.confirm) {
      draft.text = question;
      remote.draft = question;
      remote.review();
    }
  }

  @override
  void dispose() {
    remote.disconnect();
    draft.dispose();
    super.dispose();
  }

  void submit(String value) {
    final data = nav.data;
    final type = data.scope.classify(value);
    store.advance(
      type,
      data.scope,
      data.model,
      fromRemote: true,
      follow: false,
      prompt: value,
    );
    data.prompt = value;
    data.answer = store.latest!.answer;
    nav.open(Scene.answer);
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    final tv = d.couch;
    void show(RemoteView v) => setState(() => view = v);
    void connect() {
      remote.connected = true;
      show(tv ? RemoteView.connected : RemoteView.compose);
    }

    void leave() {
      remote.disconnect();
      nav.back();
    }

    Widget button(
      String name,
      IconData icon,
      VoidCallback run, {
      bool primary = false,
    }) => action(name, icon, run, tv: tv, primary: primary, first: primary);
    final items = <Widget>[
      ...switch (view) {
        RemoteView.invite || RemoteView.consent => [
          WpGlyph(Icons.devices_outlined, size: tv ? 80 : 40, color: gold),
          gap(18),
          text(
            tv ? 'Ask from your phone' : 'Connect to Living Room TV?',
            d.titleSize,
            book: true,
          ),
          gap(14),
          text(
            tv
                ? 'Open the app on your phone and choose Living Room TV. You decide when to speak or send a question.'
                : 'Only questions you approve will appear on the TV. Your notes and drafts stay on this phone.',
            d.sectionSize,
            height: 1.4,
          ),
          gap(26),
          Wrap(
            spacing: 12,
            runSpacing: 9,
            children: [
              button(
                tv ? 'Preview phone connection' : 'Connect',
                Icons.phonelink,
                connect,
                primary: true,
              ),
              if (tv)
                button(
                  'Use remote instead',
                  Icons.keyboard,
                  () => show(RemoteView.compose),
                ),
            ],
          ),
        ],
        RemoteView.study => [
          text('Quick check', d.titleSize, book: true),
          gap(18),
          text(
            'Keep the passage on your phone and the question on the TV.',
            d.sectionSize,
          ),
          gap(18),
          button(
            'Start quiz',
            Icons.quiz_outlined,
            () => nav.go(Destination.sceneQuiz),
            primary: true,
          ),
        ],
        RemoteView.connected => [
          text(nav.data.current.title, d.titleSize, book: true),
          gap(10),
          text('Through Chapter ${nav.data.chapter + 1}', d.meta),
          gap(25),
          Wrap(
            spacing: 15,
            runSpacing: 10,
            children: [
              button(
                'Talk on phone',
                Icons.mic_none,
                () => nav.go(Destination.sceneVoice),
                primary: true,
              ),
              button(
                'Ask with remote',
                Icons.keyboard,
                () => show(RemoteView.compose),
              ),
            ],
          ),
          gap(15),
          text('Phone connected · Preview only', d.meta, color: gold),
          gap(tv ? 80 : 25),
          text('Since you last read', d.sectionSize, bold: true),
          gap(20),
          Wrap(
            spacing: 13,
            runSpacing: 10,
            children: [
              button(
                'Catch me up',
                Icons.history,
                () => submit(Example.recap.prompt),
              ),
              button(
                'Quick quiz',
                Icons.quiz_outlined,
                () => nav.go(Destination.sceneQuiz),
              ),
              button(
                'Who’s who',
                Icons.people_outline,
                () => nav.go(Destination.scenePeople),
              ),
            ],
          ),
        ],
        RemoteView.compose || RemoteView.confirm => [
          text(
            tv ? 'Ask with remote' : 'Living Room TV',
            d.sectionSize,
            bold: true,
          ),
          gap(14),
          if (view == RemoteView.confirm) ...[
            text('This is what everyone will see', d.meta, color: gold),
            gap(10),
            text(remote.preview ?? '', d.sectionSize, book: true),
            gap(20),
            Wrap(
              spacing: 10,
              runSpacing: 12,
              children: [
                button('Send to TV', Icons.send, () {
                  final q = remote.consume();
                  if (q != null) submit(q);
                }, primary: true),
                button('Edit', Icons.edit, () => show(RemoteView.compose)),
              ],
            ),
          ] else ...[
            TextField(
              controller: draft,
              decoration: const InputDecoration(
                labelText: 'Ask about this book',
                filled: true,
              ),
              onChanged: (s) => remote.draft = s,
            ),
            gap(20),
            Wrap(
              spacing: 14,
              runSpacing: 9,
              children: [
                button(tv ? 'Ask' : 'Preview on TV', Icons.tv, () {
                  if (tv) {
                    if (draft.text.trim().isNotEmpty) submit(draft.text.trim());
                    return;
                  }
                  remote.review();
                  if (remote.preview != null) show(RemoteView.confirm);
                }, primary: true),
                button(question, Icons.chat_outlined, () {
                  draft.text = question;
                  remote.draft = question;
                }),
                if (!tv)
                  button(
                    'Read privately',
                    Icons.menu_book,
                    () => show(RemoteView.passage),
                  ),
              ],
            ),
          ],
        ],
        RemoteView.passage => [
          text('Chapter 6 · The river gate', d.meta, color: gold),
          gap(14),
          text(quote, d.sectionSize, book: true, height: 1.45),
          gap(22),
          button(
            'Back to remote',
            Icons.chevron_left,
            () => show(RemoteView.compose),
            primary: true,
          ),
        ],
      },
    ];
    return Stack(
      fit: StackFit.expand,
      children: [
        Light(nav.data.book, dim: tv ? .18 : .78),
        Padding(
          padding: EdgeInsets.fromLTRB(
            d.gutter,
            d.top + 8,
            d.gutter,
            d.bottom + 8,
          ),
          child: Column(
            children: [
              between([
                Jacket(nav.data.book, tv ? 52 : 32),
                button(
                  remote.connected ? 'Disconnect' : 'Close',
                  Icons.close,
                  leave,
                ),
              ]),
              Expanded(
                child: Align(
                  alignment: tv ? Alignment.centerLeft : Alignment.center,
                  child: SingleChildScrollView(
                    child: ConstrainedBox(
                      constraints: BoxConstraints(maxWidth: tv ? 950 : 590),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: items,
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
