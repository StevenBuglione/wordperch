import 'package:material_ui/material_ui.dart';

import '../../data/api/models.g.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';

extension AdminsOnlyAccess on AdminAccess {
  bool get adminsOnly =>
      !linked && unclaimed == false && appointedUntil == null;
}

class AdminsOnly extends StatelessWidget {
  const AdminsOnly({super.key});

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(20, 28, 20, 24),
    child: Column(
      children: [
        ExcludeSemantics(
          child: WpGlyph(Icons.shield_outlined, size: 56, color: muted),
        ),
        gap(18),
        Semantics(
          header: true,
          child: text(
            context.words.serverAdminsOnly,
            23,
            bold: true,
            align: TextAlign.center,
            phone: PhoneText.heading,
          ),
        ),
      ],
    ),
  );
}
