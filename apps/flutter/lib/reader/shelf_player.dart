import 'package:flutter/widgets.dart';

abstract class ShelfPlayer extends StatelessWidget {
  const ShelfPlayer({super.key});
  String? get listeningBook => null;
  String? get restingBook => null;
  Listenable? get sound => null;
  Widget atCollapse(double fraction);
}
