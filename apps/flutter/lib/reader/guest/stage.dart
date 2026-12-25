import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../data/catalog.dart';
import '../../data/conversations.dart';
import '../../domain/chat_answer.dart';
import '../../domain/screen_rest.dart';
import '../../kit.dart';
import '../ask_controller.dart';
import '../awake.dart';
import '../front/couch/lit.dart';
import '../library_session.dart';
import 'answer.dart';
import 'guest.dart';
import 'pause.dart';

class GuestStage extends StatefulWidget {
  const GuestStage(this.session, this.guest, {super.key});
  final LibrarySession session;
  final TvGuest guest;

  @override
  State<GuestStage> createState() => _GuestStageState();
}

class _GuestStageState extends State<GuestStage> {
  static const _late = Duration(seconds: 3);
  late final chat = AskController(
    Conversations(widget.session.api, widget.session.reader.id),
    feed: widget.session.activity,
  );
  late final pause = GuestPause(
    waits: () => guest.waits,
    goOn: guest.leave,
    rest: () => guest.leave(goOn: false),
  );
  final _scroll = ScrollController();
  Timer? _again;
  String? _thread, _last;
  int _asked = -1;

  TvGuest get guest => widget.guest;
  CatalogBook? get book => widget.session.onTv.value?.r.book;

  @override
  void initState() {
    super.initState();
    guest.addListener(_told);
    chat.addListener(_changed);
    HardwareKeyboard.instance.addHandler(_keyed);
    _told();
  }

  @override
  void dispose() {
    HardwareKeyboard.instance.removeHandler(_keyed);
    guest.removeListener(_told);
    chat
      ..removeListener(_changed)
      ..dispose();
    _again?.cancel();
    pause.dispose();
    _scroll.dispose();
    super.dispose();
  }

  bool _keyed(KeyEvent event) {
    if (event is KeyDownEvent) pause.stay();
    return false;
  }

  void _told() {
    final next = guest.showing;
    if (next != null && (next != _thread || guest.asked != _asked)) {
      _asked = guest.asked;
      unawaited(chat.load(next, update: next == _thread));
      _thread = next;
    }
    _changed();
  }

  ({Json? question, Json? answer}) get turn {
    final said = chat.messages;
    if (_thread == null || chat.thread?['id'] != _thread) {
      return (question: null, answer: null);
    }
    final asked = said.lastIndexWhere((m) => m['role'] == 'reader');
    final rest = said.skip(asked + 1).where((m) => m['role'] == 'assistant');
    return (question: asked < 0 ? null : said[asked], answer: rest.lastOrNull);
  }

  bool get _writing => chat.responding || chat.busy;

  void _changed() {
    if (!mounted) return;
    final now = turn;
    final id = '${now.question?['id']}/${now.answer?['id']}';
    if (id != _last) {
      _last = id;
      if (_scroll.hasClients) _scroll.jumpTo(0);
      pause.fresh();
    }
    final done = now.answer != null && !_writing && !guest.hears;
    pause.answered(done ? bodyText(now.answer!) : null);
    final waiting = _thread != null && now.answer == null && !chat.responding;
    if (!waiting) {
      _again?.cancel();
      _again = null;
    } else {
      _again ??= Timer(_late, () {
        _again = null;
        if (_thread case final id? when mounted) {
          unawaited(chat.load(id, update: true));
        }
      });
    }
    setState(() {});
  }

  KeyEventResult _read(FocusNode _, KeyEvent event) {
    final down = event.logicalKey == LogicalKeyboardKey.arrowDown;
    final up = event.logicalKey == LogicalKeyboardKey.arrowUp;
    if (event is KeyUpEvent || !down && !up || !_scroll.hasClients) {
      return KeyEventResult.ignored;
    }
    final at = _scroll.position;
    final step = at.viewportDimension * (down ? .6 : -.6);
    unawaited(
      _scroll.animateTo(
        math.min(math.max(at.pixels + step, 0), at.maxScrollExtent),
        duration: motion(context, 220),
        curve: Curves.easeOutCubic,
      ),
    );
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) => StaysAwake(
    watch: guest,
    need: () => ScreenNeed.throughout,
    child: ToneScope(
      Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
      child: Focus(
        canRequestFocus: false,
        skipTraversal: true,
        onKeyEvent: _read,
        child: Scaffold(
          backgroundColor: Tones.couch.canvas,
          body: Stack(
            fit: StackFit.expand,
            children: [
              BookSky(widget.session, book),
              GuestAnswer(
                widget.session,
                book: book,
                turn: turn,
                hears: guest.hears,
                writing: _writing,
                missed: chat.error != null && turn.answer == null,
                task: widget
                    .session
                    .activity
                    ?.state
                    .tasks[chat.thread?['liveTask']],
                scroll: _scroll,
                pause: pause,
                goOn: guest.leave,
                reads: guest.waits || book != null,
              ),
            ],
          ),
        ),
      ),
    ),
  );
}
