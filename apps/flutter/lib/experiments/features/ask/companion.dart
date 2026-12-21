import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import '../../presets.dart';
import '../library/covers.dart';
import 'conversations.dart';
import 'phone_remote.dart';
import 'remote_session.dart';

export 'remote_session.dart';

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
      show(RemoteView.connected);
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
    if (!tv && view != RemoteView.study) {
      return PhoneRemote(
        d,
        view,
        remote,
        draft,
        show: show,
        disconnect: leave,
        submit: submit,
        talk: () => nav.go(Destination.sceneVoice),
      );
    }
    final items = <Widget>[
      ...switch (view) {
        RemoteView.invite ||
        RemoteView.consent ||
        RemoteView.passage ||
        RemoteView.confirm => [
          const WpGlyph(Icons.devices_outlined, size: 80, color: gold),
          gap(18),
          text('Ask from your phone', d.titleSize, book: true),
          gap(14),
          text(
            'Open the app on your phone and choose Living Room TV. You decide when to speak or send a question.',
            d.sectionSize,
            height: 1.4,
          ),
          gap(26),
          Wrap(
            spacing: 12,
            runSpacing: 9,
            children: [
              button(
                'Preview phone connection',
                Icons.phonelink,
                connect,
                primary: true,
              ),
              button(
                'Use remote instead',
                Icons.keyboard_outlined,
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
                Icons.keyboard_outlined,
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
        RemoteView.compose => [
          text('Ask with remote', d.sectionSize, bold: true),
          gap(14),
          TextField(
            controller: draft,
            style: type(31),
            decoration: const InputDecoration(
              labelText: 'Ask about this book',
              filled: true,
            ),
          ),
          gap(20),
          Wrap(
            spacing: 14,
            runSpacing: 9,
            children: [
              button('Ask', Icons.tv, () {
                if (draft.text.trim().isNotEmpty) submit(draft.text.trim());
              }, primary: true),
              button(
                question,
                Icons.chat_bubble_outline,
                () => draft.text = question,
              ),
            ],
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
