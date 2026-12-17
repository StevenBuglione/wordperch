import '../ui/wp_glyph.dart';
import 'i18n/language.dart';
import 'dart:async';
import 'package:flutter/material.dart';
import '../data/remote.dart';
import 'library_session.dart';
import 'remote_screen.dart';

class OnTv extends StatefulWidget {
  const OnTv(this.session, {super.key});
  final LibrarySession session;
  @override
  State<OnTv> createState() => _OnTv();
}

class _OnTv extends State<OnTv> {
  Timer? timer;
  RemoteNow? current;
  bool active = false, requesting = false;
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final visible =
        TickerMode.valuesOf(context).enabled &&
        ModalRoute.isCurrentOf(context) == true;
    if (visible == active) return;
    active = visible;
    timer?.cancel();
    if (active) load();
  }

  Future<void> load() async {
    if (requesting) return;
    requesting = true;
    RemoteNow? live;
    try {
      final devices = await RemoteControl(widget.session.api).live();
      live = devices.where((v) => v.reading).firstOrNull;
    } catch (_) {
      /* An unavailable TV never blocks the library. */
    }
    requesting = false;
    if (!mounted || !active) return;
    if (current != null || live != null) setState(() => current = live);
    timer = Timer(const Duration(seconds: 15), load);
  }

  @override
  void dispose() {
    timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tv = current;
    if (tv == null) return const SizedBox.shrink();
    return ListTile(
      leading: const WpGlyph(Icons.tv),
      title: Text('Reading on ${tv.name}'),
      subtitle: Text(tv.book.title),
      trailing: Text(context.words.settingsRemote),
      onTap: () => showRemote(context, widget.session, tv.id, tv.name),
    );
  }
}
