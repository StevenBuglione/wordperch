import 'package:flutter/material.dart';
import '../data/catalog.dart';
import '../kit.dart';
import '../speech/dictation.dart';
import 'components.dart';
import 'i18n/language.dart';

/// One system prompt, as in AppModel.voice. No subscription or open
/// microphone is needed for the fallback to a typed question.
class NavigationAsk extends StatefulWidget {
  const NavigationAsk(this.open, {super.key, this.book});
  final void Function(CatalogBook? book, String? question) open;
  final CatalogBook? book;
  @override
  State<NavigationAsk> createState() => _NavigationAskState();
}

class _NavigationAskState extends State<NavigationAsk> {
  final speech = Dictation();
  late final available = speech.available();
  bool busy = false;
  @override
  void dispose() {
    speech.cancel();
    super.dispose();
  }

  Future<void> hear() async {
    if (busy) return;
    busy = true;
    try {
      final book = widget.book;
      if (!await available) {
        if (mounted && ModalRoute.isCurrentOf(context) != false) {
          widget.open(book, null);
        }
        return;
      }
      final line = (await speech.listen())?.trim();
      if (mounted &&
          line != null &&
          line.isNotEmpty &&
          ModalRoute.isCurrentOf(context) != false) {
        widget.open(book, line.characters.take(300).toString());
      }
    } finally {
      busy = false;
    }
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    return FutureBuilder<bool>(
      future: available,
      builder: (_, snapshot) => circle(
        widget.book == null
            ? context.words.appTabAsk
            : context.words.appAskAboutBook(widget.book!.title),
        snapshot.data == true ? Icons.mic_none : Icons.auto_awesome_outlined,
        hear,
        size: d.couch
            ? 65
            : d.mobile
            ? 48
            : 44,
        flat: !d.mobile,
      ),
    );
  }
}
