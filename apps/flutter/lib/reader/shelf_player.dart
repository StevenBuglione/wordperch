import 'package:flutter/widgets.dart';

abstract class ShelfPlayer extends StatelessWidget {
  const ShelfPlayer({super.key});
  String? get listeningBook => null;
  Widget atCollapse(double fraction);
}
