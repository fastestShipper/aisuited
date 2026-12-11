# Cobertura de historiales personales

Las pruebas usan exportaciones sintéticas de manos terminadas. Cada fila documenta las combinaciones ejercitadas en la biblioteca de escritorio. Las muestras se encuentran en [fixtures](../escritorio/tests/fixtures/).

| Sala | Juego y formato | Muestra | Comprobación |
| --- | --- | --- | --- |
| PokerStars | Torneo NLHE | matriz-pokerstars.txt, 1 mano | Jugador, cartas, cobro en repetición, marca y reimportación sin duplicados |
| GGPoker | Torneo NLHE | matriz-gg.txt, 2 manos | Jugador, cartas, cobros, marcas y reimportación |
| Winning Poker Network (WPN) | Torneo NLHE | matriz-wpn.txt, 1 mano | Jugador, cartas, cobro, marca y reimportación |
| CoinPoker | Torneo NLHE | matriz-coinpoker.txt, 1 mano | Jugador, cartas, cobro, marca y reimportación |
| iPoker | Torneo NLHE en XML | matriz-ipoker.xml, 2 manos | Jugador, cartas, marcas y reimportación. Una mano devuelve 100 fichas, reparte 200 y deja un neto de +100 al jugador. El informe del torneo distingue coste de 10 EUR y premio de 0 EUR. |
| PokerStars | Cash NLHE y PLO4 | river-nlhe.txt y side-pot-plo4.txt | Cartas, cronología, netos de −2,25 y −1,50, filtro de river con bote lateral e importación desde ZIP |
| GGPoker | Cash NLHE y PLO4 | gg-cash-nlhe-plo4.txt | Dos manos por sesión de importación, clasificación cash y filtro de river |
| PokerStars | Cash PLO5, PLO6 y PLO4 Hi/Lo | matriz-omaha.txt, 3 manos | Cinco, seis y cuatro cartas respectivamente. Netos de +0,37, +0,15 y +0,82. Cobros documentados de 0,67, 0,25 y 1,72. |

[Pruebas de importación, conciliación y recuperación](../escritorio/tests/biblioteca.rs) · [Pruebas de biblioteca, filtros y contenedores](../escritorio/tests/library.rs) · [Recorrido por la interfaz nativa](README.md)

## Alcance

La repetición de Omaha muestra el reparto declarado en el historial. Las métricas que requieren evaluar quién ganó al showdown (W$SD y WWSF) se calculan en Hold’em. La cobertura de PLO5, PLO6 y PLO4 Hi/Lo corresponde a cash de PokerStars. Short Deck, otros tamaños de mano y combinaciones sin lector habilitado aparecen entre las omisiones.

Los resúmenes personales de torneo se concilian por sala e identificador. El ROI requiere tanto coste como premio en la misma moneda. Los [casos de prueba](../escritorio/tests/biblioteca.rs) cubren reentrada, bounty, premio cero, premio desconocido, discrepancia con ajustes manuales y monedas incompatibles.

El importador acepta texto, XML, ZIP (con un nivel de ZIP anidado) y RAR de un volumen. El caso RAR de esta tanda usa [una entrada almacenada](../escritorio/tests/fixtures/sesion-stored.rar). Los límites por archivo son 128 MiB de entrada, 32 MiB por texto, 256 MiB descomprimidos por contenedor y 2.048 entradas. La lista de motivos de omisión muestra hasta doce ejemplos por importación.
