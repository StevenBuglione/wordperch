import 'package:flutter/widgets.dart';

import 'library_session.dart';

mixin Rereads<W extends StatefulWidget> on State<W> {
  LibrarySession get source;
  void reread();
  bool _seen = true, _owed = false;
  bool get inView => _seen;

  @override
  void initState() {
    super.initState();
    source.addListener(_told);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _seen = TickerMode.valuesOf(context).enabled;
    if (!_seen || !_owed) return;
    _owed = false;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) reread();
    });
  }

  void _told() {
    if (source.quietly && !_seen) {
      _owed = true;
    } else {
      reread();
    }
  }

  void stopRereading() => source.removeListener(_told);

  @override
  void dispose() {
    stopRereading();
    super.dispose();
  }
}
