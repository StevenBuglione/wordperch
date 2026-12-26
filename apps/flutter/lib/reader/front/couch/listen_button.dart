import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../ui/couch/button.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../tv_controls.dart';
import 'here_time.dart';

class ListenButton extends StatefulWidget {
  const ListenButton(
    this.session,
    this.book, {
    required this.here,
    required this.open,
    required this.hold,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final HereTime? here;
  final VoidCallback open;
  final void Function(BuildContext button) hold;

  @override
  State<ListenButton> createState() => _ListenButtonState();
}

class _ListenButtonState extends State<ListenButton> {
  late final _onTv = widget.session.onTv;
  TvControls? _heard;
  bool _reads = false;

  @override
  void initState() {
    super.initState();
    _onTv.addListener(_opened);
    _follow();
    _reads = _now;
  }

  @override
  void dispose() {
    _onTv.removeListener(_opened);
    _heard?.removeListener(_changed);
    super.dispose();
  }

  bool get _now {
    final controls = _heard;
    return controls != null &&
        controls.r.bookId == widget.book.id &&
        controls.playing;
  }

  void _follow() {
    _heard?.removeListener(_changed);
    _heard = _onTv.value?..addListener(_changed);
  }

  void _opened() {
    _follow();
    _changed();
  }

  void _changed() {
    if (_now == _reads) return;
    if (SchedulerBinding.instance.schedulerPhase ==
        SchedulerPhase.persistentCallbacks) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _redraw());
    } else {
      _redraw();
    }
  }

  void _redraw() {
    if (mounted) setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words, place = widget.here;
    final reads = _reads = _now;
    final name = reads ? words.couchPause : words.settingsListen;
    final icon = reads ? Icons.pause : Icons.play_arrow_rounded;
    return CouchButton(
      name,
      icon,
      reads ? _heard!.pause : widget.open,
      value: reads ? null : place?.time,
      face: place == null
          ? null
          : HereLine(
              HereTime(switch (place.time) {
                final time? when !reads => '$name · $time',
                _ => null,
              }, place.share),
              size: 29,
              bar: const Size(54, 7),
              gap: 16,
              timeless: name,
              icon: icon,
            ),
      hold: () => widget.hold(context),
      first: true,
    );
  }
}
