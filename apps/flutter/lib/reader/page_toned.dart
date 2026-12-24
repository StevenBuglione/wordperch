import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import 'device_style.dart';
import 'display_options.dart';
import 'page_tone.dart';
import 'reading_session.dart';

class PageToned extends StatelessWidget {
  const PageToned(this.reader, {required this.child, super.key});
  final ReadingSession reader;
  final Widget child;

  @override
  Widget build(BuildContext context) => !displayOf(context).mobile
      ? child
      : ListenableBuilder(
          listenable: reader,
          child: child,
          builder: (context, child) {
            if (reader.focus || reader.listening) return child!;
            final paper = PageTone.of(
              context,
              reader,
            ).palette(context).background;
            final tone = pageControlsTone(context, paper);
            return ToneScope(
              tone,
              child: Theme(data: readerTheme(tone, phone: true), child: child!),
            );
          },
        );
}
