import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import '../ui/glass_menu.dart';
import '../ui/menu_look.dart';
import 'book_actions.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';

class CoverPress extends StatelessWidget {
  const CoverPress(
    this.session,
    this.book,
    this.name,
    this.open,
    this.child, {
    this.radius = 10,
    this.grow = true,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final String name;
  final VoidCallback open;
  final Widget child;
  final bool grow;
  final double radius;

  Future<void> preview(BuildContext context) async {
    final outcome = await showGlassPopover<BookMenuResult>(
      context,
      dismiss: context.words.commonClose,
      origin: AlignmentDirectional.topCenter,
      width: MenuLook.widthOf(context),
      builder: (_) => BookActions(session, book, compact: true, preview: true),
    );
    if (context.mounted && outcome == BookMenuResult.about) open();
  }

  @override
  Widget build(BuildContext context) => Press(
    name,
    open,
    child,
    radius: radius,
    grow: grow,
    onLongPress: displayOf(context).mobile && !session.offline
        ? () => preview(context)
        : null,
  );
}
