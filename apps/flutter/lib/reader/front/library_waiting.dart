import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../i18n/language.dart';
import 'parts.dart';

class LibraryWaiting extends StatelessWidget {
  const LibraryWaiting({super.key});

  @override
  Widget build(BuildContext context) => Semantics(
    label: context.words.commonLoading,
    child: TilePairs([
      for (var i = 0; i < (displayOf(context).abreast ? 3 : 4); i++)
        Container(
          height: 118,
          decoration: BoxDecoration(
            color: tabFill(Tones.of(context)),
            borderRadius: BorderRadius.circular(UiCorner.lifted),
          ),
        ),
    ]),
  );
}
