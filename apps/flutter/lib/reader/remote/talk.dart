import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/remote.dart';
import '../components.dart';
import '../composer/dock.dart';
import '../composer/hub.dart';
import '../library_session.dart';
import 'desk.dart';
import 'where.dart';

class RemoteTalk extends StatefulWidget {
  const RemoteTalk(this.session, this.book, this.desk, {this.asked, super.key});
  final LibrarySession session;
  final CatalogBook? book;
  final RemoteDesk desk;
  final RemoteHanded? asked;

  static const _composer = 62.0;

  static double room(RemoteDesk desk) =>
      _composer + (desk.shows && desk.answers ? AnswerWhere.height + 18 : 0);

  static double foot(BuildContext context) => math.max(
    MediaQuery.viewInsetsOf(context).bottom + 10,
    math.max(MediaQuery.viewPaddingOf(context).bottom, 16),
  );

  @override
  State<RemoteTalk> createState() => _RemoteTalkState();
}

class _RemoteTalkState extends State<RemoteTalk> {
  late final hub = ChatHub(context, widget.session);
  bool _away = false, _talked = false, _due = false, _told = false;
  String? _shown;

  RemoteDesk get desk => widget.desk;
  bool get _onTv => desk.shows && !desk.private;
  String? get _thread => hub.desk.chat.thread?['id'] as String?;

  @override
  void initState() {
    super.initState();
    unawaited(_begin());
    hub.desk.chat.draft.addListener(_occupied);
    hub.desk.sent.addListener(_sent);
    hub.desk.chat.addListener(_answers);
    hub.live.on.addListener(_talking);
    hub.live.addListener(_speaks);
  }

  Future<void> _begin() async {
    final asked = widget.asked;
    var book = widget.book;
    if (asked?.book case final id? when id != book?.id) {
      try {
        book = await widget.session.catalog.book(id);
      } on Object catch (_) {}
    }
    if (mounted) await hub.start(asked?.target, book: book);
    _ready();
  }

  void _ready() {
    if (!mounted) return;
    final chat = hub.desk;
    desk.answers =
        chat.chat.models != null && !chat.unconnected || hub.live.ready;
  }

  void _occupied() =>
      desk.occupied = _talked || hub.desk.chat.draft.text.trim().isNotEmpty;

  @override
  void dispose() {
    hub.desk.chat.draft.removeListener(_occupied);
    desk.occupied = false;
    hub.desk.sent.removeListener(_sent);
    hub.desk.chat.removeListener(_answers);
    hub.live.on.removeListener(_talking);
    hub.live.removeListener(_speaks);
    if (_told) desk.last('hear:off');
    hub.dispose();
    super.dispose();
  }

  void _hear({required bool on}) {
    if (_told == on) return;
    _told = on;
    unawaited(desk.send('hear:${on ? 'on' : 'off'}'));
  }

  void _show(String thread) {
    _shown = thread;
    unawaited(desk.send('show:$thread', expect: {'showing': thread}));
  }

  void _talking() {
    final on = hub.live.on.value;
    if (on == _talked) return;
    _talked = on;
    _occupied();
    if (_onTv) {
      if (!on) {
        if (hub.live.state?.thread ?? _thread case final said?) _show(said);
      }
      _hear(on: on);
      return;
    }
    if (_told) return _hear(on: false);
    on ? desk.hush() : desk.goOn();
  }

  void _speaks() {
    _ready();
    if (!_talked || !_onTv) return;
    final thread = hub.live.state?.thread;
    if (thread != null && thread != _shown) _show(thread);
  }

  void _choose(bool onTv) {
    desk.keepPrivate(on: !onTv);
    if (!onTv) {
      final live = _talked;
      _due = false;
      _shown = null;
      _told = false;
      unawaited(desk.send('show:none', expect: {'showing': null}));
      if (live) desk.hush();
    } else if (_talked) {
      _hear(on: true);
      _shown = null;
      _speaks();
    }
    setState(() {});
  }

  void _answers() {
    if (!mounted) return;
    _ready();
    final chat = hub.desk.chat;
    if (_due && chat.error != null) {
      _due = false;
      toast(context, chat.error!);
    }
    final asked = chat.messages.lastOrNull?['role'] == 'reader';
    if (_due && _thread != null && (asked || chat.responding)) {
      _due = false;
      _show(_thread!);
    }
    setState(() {});
  }

  Future<void> _sent() async {
    if (_away || !mounted) return;
    if (_onTv) {
      hub.desk.focus.unfocus();
      setState(() => _due = true);
      return;
    }
    desk.hush();
    await _open();
    if (mounted && !hub.live.on.value) desk.goOn();
  }

  Future<void> _open() async {
    setState(() => _away = true);
    hub.desk.focus.unfocus();
    await showPage<void>(
      context,
      ChatRoute.within(hub),
      location: ReaderLocation([
        'ask',
        widget.book?.id ?? 'tv',
      ], widget.book?.title ?? ''),
    );
    if (!mounted) return;
    hub.desk.focus.unfocus();
    setState(() => _away = false);
  }

  void _takeOff() {
    _shown = null;
    unawaited(desk.send('show:none', expect: {'showing': null}));
  }

  @override
  Widget build(BuildContext context) {
    if (_away) return const SizedBox.shrink();
    final foot = RemoteTalk.foot(context);
    final now = desk.now, chat = hub.desk.chat;
    return Stack(
      fit: StackFit.expand,
      children: [
        Padding(
          padding: EdgeInsets.only(bottom: foot),
          child: ChatDock(
            hub.desk,
            active: true,
            safeBottom: 0,
            talk: hub.talk,
            live: hub.live,
          ),
        ),
        if (desk.shows && desk.answers)
          ListenableBuilder(
            listenable: hub.desk.height,
            builder: (context, child) => Positioned(
              left: 16,
              right: 16,
              bottom: foot + hub.desk.height.value + 10,
              child: child!,
            ),
            child: AnswerWhere(
              now?.name ?? '',
              onTv: _onTv,
              choose: _choose,
              shown: _onTv && _thread != null && now?.showing == _thread,
              finding: _due || chat.responding || chat.busy,
              chat: () => unawaited(_open()),
              takeOff: _takeOff,
            ),
          ),
      ],
    );
  }
}
