import 'dart:async';

import 'package:a2ui_flutter/a2ui_flutter.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/cards/page.dart';
import '../../ui/cards/recap.dart';
import '../../ui/cards/shell.dart';
import '../../ui/haptics.dart';
import '../../ui/motion.dart';
import '../../ui/phone_composer.dart';
import '../../ui/typography.dart';
import '../../ui/wp_glyph.dart';
import 'agent.dart';
import 'scenes.dart';
import 'story_data.dart';

class _Turn {
  _Turn.mine(this.text) : mine = true, card = null, working = false;
  _Turn.reply() : mine = false, text = '', card = null, working = true;
  final bool mine;
  String text;
  String? card;
  bool working;
}

class ChatPage extends StatefulWidget {
  const ChatPage(this.agent, {super.key});
  final MockAgent agent;
  @override
  State<ChatPage> createState() => _ChatPageState();
}

class _ChatPageState extends State<ChatPage> {
  final turns = <_Turn>[];
  final field = TextEditingController();
  final scroll = ScrollController();
  final keys = <String, GlobalKey>{};
  int made = 0;
  bool busy = false;

  MockAgent get agent => widget.agent;

  static const first = [
    'Who can Lucy trust?',
    'What was that ship about?',
    'Quiz me on Chapter 2',
    'Compare Lucy and Mina',
    'When would I finish?',
  ];

  @override
  void initState() {
    super.initState();
    agent.onAction = (name, context) async {
      if (name == 'ask') {
        unawaited(ask('${context['text']}'));
      } else if (name == 'answer') {
        await Future<void>.delayed(const Duration(milliseconds: 620));
        final q = quizQuestions.first;
        agent.put('quiz', '/quiz/note', q['note']);
        agent.put('quiz', '/quiz/answer', q['answer']);
      }
    };
    scheduleMicrotask(() => suggest('start', first));
  }

  @override
  void dispose() {
    field.dispose();
    scroll.dispose();
    super.dispose();
  }

  void suggest(String id, List<String> items) => agent.open(
    id,
    [
      part('root', 'Suggestions', {
        'items': items,
        'chosen': at('/chosen'),
        'onAsk': event('ask', {'text': at('/chosen')}),
      }),
    ],
    {'chosen': ''},
  );

  Future<void> rest(int ms) => Future<void>.delayed(Duration(milliseconds: ms));

  void down() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!scroll.hasClients) return;
    unawaited(
      scroll.animateTo(
        scroll.position.maxScrollExtent,
        duration: motion(context, 520),
        curve: Curves.easeOutCubic,
      ),
    );
  });

  Future<void> ask(String words) async {
    if (busy || words.trim().isEmpty) return;
    Haptics.press();
    field.clear();
    for (final id in ['start', 'next']) {
      agent.close(id);
    }
    final reply = _Turn.reply();
    setState(() {
      busy = true;
      turns.add(_Turn.mine(words.trim()));
    });
    down();
    await rest(380);
    if (!mounted) return;
    setState(() => turns.add(reply));
    down();
    await rest(900);
    if (!mounted) return;
    final low = words.toLowerCase();
    if (low.contains('changed')) {
      await answer(
        reply,
        'More than anyone. Drag across her chapters and watch her go from waiting for letters to running through the dark.',
        () {
          reply.card = 'portrait';
          agent.open('portrait', [
            part('root', 'Stack', {
              'children': ['mina', 'seen'],
            }),
            ...Scenes.minaParts(),
          ], Scenes.book(8));
        },
        ['Compare Lucy and Mina', 'What was that ship about?'],
      );
    } else if (low.contains('mina') && !low.contains('compare')) {
      await answer(
        reply,
        'She’s the bridge. Mina is the only friend Lucy and Jonathan share, so she’s in the best place to see that their two stories are one.',
        () {
          if (!agent.surfaces.containsKey('people')) people('mina', reply);
          agent.put('people', '/focus', 'mina');
        },
        ['How has Mina changed?', 'What was that ship about?'],
      );
      show('people');
    } else if (low.contains('trust') ||
        low.contains('lucy') && !low.contains('compare')) {
      await answer(
        reply,
        'Nearly everyone around Lucy is trying to help her. The danger is the one person none of them has named yet.',
        () => people('lucy', reply),
        ['What about Mina?', 'Quiz me on Chapter 2'],
      );
    } else if (low.contains('ship') || low.contains('demeter')) {
      await answer(
        reply,
        'It’s how he gets to England. The crew vanish one at a time, and the captain writes it down to the end.',
        () {
          reply.card = 'ship';
          agent.open('ship', [
            part('root', 'Stack', {
              'children': ['quote', 'map'],
            }),
            part('quote', 'Passage', {...passage, 'onOpen': event('read')}),
            Scenes.mapPart(),
          ], Scenes.book(2));
          unawaited(rest(900).then((_) => agent.put('ship', '/chapter', 7)));
        },
        ['Who can Lucy trust?', 'How tense has it been?'],
      );
    } else if (low.contains('quiz')) {
      await answer(reply, 'One from the castle, then.', () {
        reply.card = 'quiz';
        agent.close('quiz');
        agent.open(
          'quiz',
          [
            part('root', 'Stack', {
              'children': ['quiz'],
            }),
            Scenes.quizPart(),
          ],
          {
            'quiz': {
              'question': quizQuestions.first['question'],
              'options': quizQuestions.first['options'],
              'picked': -1,
              'answer': -1,
              'note': '',
              'number': 1,
              'total': 1,
              'marks': <Object?>[],
            },
          },
        );
      }, ['Compare Lucy and Mina', 'When would I finish?']);
    } else if (low.contains('compare')) {
      await answer(
        reply,
        'They’re best friends, and almost opposites. Lucy is loved by everyone. Mina is the one who gets things done.',
        () {
          reply.card = 'versus';
          agent.open('versus', [
            part('root', 'Versus', {
              'left': 'Lucy',
              'right': 'Mina',
              'rows': [
                {'label': 'Time on the page', 'left': .7, 'right': .85},
                {
                  'label': 'Told the truth by others',
                  'left': .15,
                  'right': .45,
                },
                {'label': 'Acts on what she sees', 'left': .3, 'right': .95},
                {'label': 'In danger so far', 'left': 1.0, 'right': .3},
              ],
            }),
          ]);
        },
        ['Who can Lucy trust?', 'What about Mina?'],
      );
    } else if (low.contains('finish') || low.contains('long')) {
      await answer(
        reply,
        'You have 5 hours 12 minutes left. Drag to see what each night buys you.',
        () {
          reply.card = 'plan';
          agent.open(
            'plan',
            [
              part('root', 'Stack', {
                'children': ['plan'],
              }),
              Scenes.planPart(),
            ],
            {
              'minutes': 20,
              'left': 312,
              'today': '2026-12-22',
              'started': false,
            },
          );
        },
        ['What should I read next?', 'Quiz me on Chapter 2'],
      );
    } else if (low.contains('tense') || low.contains('scary')) {
      await answer(
        reply,
        'It breathes. Each frightening stretch is followed by a chapter of ordinary life, which is why the next one lands.',
        () {
          reply.card = 'tide';
          agent.open('tide', [
            part('root', 'Stack', {
              'children': ['mood'],
            }),
            Scenes.moodPart(),
          ], Scenes.book(12));
        },
        ['What was that ship about?', 'Who can Lucy trust?'],
      );
    } else {
      await answer(
        reply,
        'This preview only knows a few questions, so I can’t answer that one yet. These all work.',
        () {},
        first,
      );
    }
    if (mounted) setState(() => busy = false);
  }

  void people(String focus, _Turn reply) {
    reply.card = 'people';
    agent.open('people', [
      part('root', 'Stack', {
        'children': ['people'],
      }),
      Scenes.peoplePart('Everyone so far'),
    ], Scenes.book(12));
    unawaited(rest(700).then((_) => agent.put('people', '/focus', focus)));
  }

  Future<void> answer(
    _Turn reply,
    String text,
    VoidCallback card,
    List<String> next,
  ) async {
    setState(() {
      reply
        ..working = false
        ..text = text;
    });
    down();
    await rest(360 + text.split(' ').length * 48);
    if (!mounted) return;
    card();
    setState(() {});
    await rest(520);
    if (!mounted) return;
    down();
    await rest(500);
    if (!mounted) return;
    suggest('next', next);
    down();
  }

  void show(String id) => WidgetsBinding.instance.addPostFrameCallback((_) {
    final context = keys[id]?.currentContext;
    if (context == null) return;
    unawaited(
      Scrollable.ensureVisible(
        context,
        duration: const Duration(milliseconds: 700),
        curve: Curves.easeInOutCubic,
        alignment: .2,
      ),
    );
  });

  Widget surface(String id) {
    final found = agent.surfaces[id];
    return found == null
        ? const SizedBox.shrink()
        : KeyedSubtree(
            key: keys.putIfAbsent(id, GlobalKey.new),
            child: A2uiSurface(key: ObjectKey(found), surface: found),
          );
  }

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    return ListenableBuilder(
      listenable: agent,
      builder: (context, _) => Stack(
        children: [
          const Positioned.fill(child: BookSky(draculaCover, strength: .38)),
          ListView(
            controller: scroll,
            padding: EdgeInsets.fromLTRB(
              16,
              safe.top + 64,
              16,
              safe.bottom + 96,
            ),
            children: [
              if (turns.isEmpty)
                Padding(
                  padding: const EdgeInsets.fromLTRB(6, 96, 6, 26),
                  child: Entrance(
                    child: Text(
                      'What’s on your mind about Dracula?',
                      style: type(
                        38,
                        book: true,
                        weight: FontWeight.w500,
                        height: 1.08,
                        tracking: -.9,
                        optical: true,
                      ),
                    ),
                  ),
                ),
              surface('start'),
              for (final turn in turns) _bubble(turn),
              surface('next'),
            ],
          ),
          const TopFade(),
          Positioned(
            left: 12,
            right: 12,
            bottom: safe.bottom + 4,
            child: PhoneComposer(
              compact: true,
              field: Padding(
                padding: const EdgeInsets.symmetric(vertical: 11),
                child: TextField(
                  controller: field,
                  minLines: 1,
                  maxLines: 4,
                  onSubmitted: ask,
                  textInputAction: TextInputAction.send,
                  cursorColor: BookTint.of(context).accent,
                  style: type(17, height: 1.3),
                  decoration: InputDecoration.collapsed(
                    hintText: 'Ask about Dracula',
                    hintStyle: type(
                      17,
                      color: const Color(0xffa39ea4),
                      height: 1.3,
                    ),
                  ),
                ),
              ),
              action: Semantics(
                button: true,
                label: 'Send',
                child: GestureDetector(
                  onTap: () => ask(field.text),
                  child: ListenableBuilder(
                    listenable: field,
                    builder: (context, _) => AnimatedContainer(
                      duration: motion(context, 200),
                      width: 44,
                      height: 44,
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        color: field.text.isEmpty
                            ? const Color(0x24ffffff)
                            : Colors.white,
                      ),
                      child: WpGlyph(
                        Icons.arrow_upward,
                        size: 21,
                        color: field.text.isEmpty
                            ? const Color(0xffb5b0b6)
                            : Colors.black,
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _bubble(_Turn turn) {
    if (turn.mine) {
      return Entrance(
        child: Align(
          alignment: Alignment.centerRight,
          child: Container(
            margin: const EdgeInsets.only(left: 54, top: 14, bottom: 14),
            padding: const EdgeInsets.symmetric(horizontal: 17, vertical: 11),
            decoration: BoxDecoration(
              color: const Color(0xff39353b),
              borderRadius: BorderRadius.circular(23),
            ),
            child: Text(turn.text, style: type(17, height: 1.35)),
          ),
        ),
      );
    }
    return Padding(
      padding: const EdgeInsets.only(bottom: 16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 14,
        children: [
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 6),
            child: turn.working
                ? const Align(alignment: Alignment.centerLeft, child: Musing())
                : Reveal(turn.text, delay: 0, style: type(18, height: 1.45)),
          ),
          if (turn.card case final card?) surface(card),
        ],
      ),
    );
  }
}

class Musing extends StatelessWidget {
  const Musing({super.key});
  @override
  Widget build(BuildContext context) => Ambient(
    seconds: 2,
    builder: (context, turn, child) => ShaderMask(
      shaderCallback: (r) => LinearGradient(
        colors: const [Color(0xff7d787f), Colors.white, Color(0xff7d787f)],
        stops: [
          (turn * 1.6 - .5).clamp(0, 1),
          (turn * 1.6 - .3).clamp(0, 1),
          (turn * 1.6 - .1).clamp(0, 1),
        ],
      ).createShader(r),
      child: child,
    ),
    child: Text('Looking through Chapters 1 to 13', style: type(17)),
  );
}
