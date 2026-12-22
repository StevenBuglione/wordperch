import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/conversations.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';

class ReadFurther extends StatefulWidget {
  const ReadFurther(this.remote, this.book, {this.changed, super.key});
  final Conversations remote;
  final String book;
  final ValueChanged<bool>? changed;
  @override
  State<ReadFurther> createState() => _ReadFurtherState();
}

class _ReadFurtherState extends State<ReadFurther> {
  bool behind = false;
  bool counting = false;

  @override
  void initState() {
    super.initState();
    unawaited(check());
  }

  void show(bool value) {
    setState(() => behind = value);
    widget.changed?.call(value);
  }

  Future<void> check() async {
    try {
      final found = await widget.remote.behind(widget.book);
      if (mounted) show(found);
    } on Object catch (_) {}
  }

  Future<void> count() async {
    if (counting) return;
    setState(() => counting = true);
    try {
      await widget.remote.catchUp(widget.book);
      if (mounted) show(false);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => counting = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    if (!behind) return const SizedBox.shrink();
    final words = context.words;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 8),
      child: Container(
        decoration: pane(radius: 16),
        padding: const EdgeInsets.all(14),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 8,
          children: [
            text(words.readerChatReadFurther, 15, height: 1.35),
            action(
              counting
                  ? words.readerXrayCounting
                  : words.readerChatCountToPlace,
              Icons.done,
              count,
            ),
          ],
        ),
      ),
    );
  }
}
