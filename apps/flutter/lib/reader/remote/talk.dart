import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';

import '../components.dart';
import '../composer/dock.dart';
import '../composer/hub.dart';
import '../library_session.dart';

class RemoteTalk extends StatefulWidget {
  const RemoteTalk(
    this.session,
    this.book, {
    required this.quiet,
    required this.goOn,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook? book;
  final VoidCallback quiet, goOn;

  static const room = 62.0;

  static double foot(BuildContext context) => math.max(
    MediaQuery.viewInsetsOf(context).bottom + 10,
    math.max(MediaQuery.viewPaddingOf(context).bottom, 16),
  );

  @override
  State<RemoteTalk> createState() => _RemoteTalkState();
}

class _RemoteTalkState extends State<RemoteTalk> {
  late final hub = ChatHub(context, widget.session);
  bool _away = false, _talked = false;

  @override
  void initState() {
    super.initState();
    unawaited(hub.start(null, book: widget.book));
    hub.desk.sent.addListener(_sent);
    hub.live.on.addListener(_talking);
  }

  @override
  void dispose() {
    hub.desk.sent.removeListener(_sent);
    hub.live.on.removeListener(_talking);
    hub.dispose();
    super.dispose();
  }

  void _talking() {
    final on = hub.live.on.value;
    if (on == _talked) return;
    _talked = on;
    on ? widget.quiet() : widget.goOn();
  }

  Future<void> _sent() async {
    if (_away || !mounted) return;
    widget.quiet();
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
    if (!hub.live.on.value) widget.goOn();
  }

  @override
  Widget build(BuildContext context) => _away
      ? const SizedBox.shrink()
      : Padding(
          padding: EdgeInsets.only(bottom: RemoteTalk.foot(context)),
          child: ChatDock(
            hub.desk,
            active: true,
            safeBottom: 0,
            talk: hub.talk,
            live: hub.live,
          ),
        );
}
