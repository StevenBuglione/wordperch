import 'package:flutter/widgets.dart';

import 'library_session.dart';
import 'music/reading_music.dart';
import 'shelf_player.dart';

typedef SoundDesk = ({
  LibrarySession session,
  ValueNotifier<bool> calling,
  ShelfPlayer? Function(BuildContext context, {GlobalKey? key}) bar,
});

class SoundHost extends StatefulWidget {
  const SoundHost({required this.child, super.key});
  final Widget child;

  static SoundHostState? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<_Held>()?.host;

  @override
  State<SoundHost> createState() => SoundHostState();
}

class SoundHostState extends State<SoundHost> {
  final desk = ValueNotifier<SoundDesk?>(null);
  final music = ValueNotifier<ReadingMusic?>(null);

  @override
  void dispose() {
    desk.dispose();
    music.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => _Held(this, child: widget.child);
}

class _Held extends InheritedWidget {
  const _Held(this.host, {required super.child});
  final SoundHostState host;

  @override
  bool updateShouldNotify(_Held old) => host != old.host;
}
