import 'package:flutter/material.dart';

const curve = Curves.easeOutCubic;
Duration motion(BuildContext c, int ms) => MediaQuery.disableAnimationsOf(c)
    ? Duration.zero
    : Duration(milliseconds: ms);
