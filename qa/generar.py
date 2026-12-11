"""Test histories authored for aiSuited; all seats, games and amounts are synthetic."""
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
import sys

def history(index, omaha, hero_wins):
    game = "Omaha Pot Limit" if omaha else "Hold'em No Limit"
    hero = "As Ad 9h 8h" if omaha else "As Ad"
    villain = "Ks Kd 7h 6h" if omaha else "Ks Kd"
    river = "Ac" if hero_wins else "Kc"
    winner = "Hero" if hero_wins else "Sample"
    return f"""PokerStars Hand #{700000000000 + index}:  {game} ($0.50/$1.00 USD) - 2026/01/01 12:{index % 60:02d}:00 ET
Table 'aiSuited example' 2-max Seat #1 is the button
Seat 1: Hero ($100 in chips)
Seat 2: Sample ($100 in chips)
Hero: posts small blind $0.50
Sample: posts big blind $1
*** HOLE CARDS ***
Dealt to Hero [{hero}]
Hero: calls $0.50
Sample: checks
*** FLOP *** [2c 3d 5s]
Sample: checks
Hero: checks
*** TURN *** [2c 3d 5s] [Th]
Sample: checks
Hero: checks
*** RIVER *** [2c 3d 5s Th] [{river}]
Sample: bets $2
Hero: calls $2
*** SHOW DOWN ***
Sample: shows [{villain}]
Hero: shows [{hero}]
{winner} collected $6 from pot
*** SUMMARY ***
Total pot $6 | Rake $0
Board [2c 3d 5s Th {river}]
Seat 1: Hero (button) (small blind) showed [{hero}] and {'won ($6)' if hero_wins else 'lost'}
Seat 2: Sample (big blind) showed [{villain}] and {'lost' if hero_wins else 'won ($6)'}
"""
def main():
    dest=Path(sys.argv[1])
    dest.mkdir(parents=True, exist_ok=True)
    text="\n\n".join(history(i,i%2==0,i>2) for i in range(1,5))
    (dest/"sesión de prueba.txt").write_text(text,encoding="utf-8")
    with ZipFile(dest/"sesión de prueba.zip","w",ZIP_DEFLATED) as z:
        z.writestr("sesión de prueba.txt",text)
if __name__=="__main__":
    main()
