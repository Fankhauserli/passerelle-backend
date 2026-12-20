---
title: "09 IUPAC, Reaktionsmechanismen und Quantitative Analytik"
subject: "Chemie"
chapter: 9
tags:
  - passerelle2027
  - chemie
  - iupac
  - reaktionsmechanismen
  - analytik
  - puffer
  - elektrochemie
bm_gap: "sehr hoch"
status: "offen"
estimated_hours: 18
---

# 09 IUPAC, Reaktionsmechanismen und Quantitative Analytik

Dieses Vertiefungskapitel schliesst die grösste Lücke zwischen der Berufsmaturität (BM) und den verbindlichen Anforderungen der Schweizerischen Maturitätskommission (SMK 2023) in Chemie. Es verbindet die systematische Sprache der organischen Chemie (IUPAC-Nomenklatur und Stereochemie) mit dem mechanistischen Verständnis zentraler Reaktionstypen ($S_R$, $A_E$, $S_N1$/$S_N2$, Veresterung/Verseifung) und führt dich schliesslich durch die prüfungsrelevantesten quantitativen Rechenverfahren der analytischen und physikalischen Chemie: Löslichkeitsprodukt, Puffergleichungen, Titrationen, Faraday-Gesetze und die Nernst-Gleichung.

> [!info] Prüfungsrelevanz (SMK 2023)
> Aufgaben zu Reaktionsmechanismen, Pufferrechnungen und Elektrochemie gehören an den Passerellen-Prüfungen zu den punktestärksten Themenblöcken. Achte bei jeder Rechnung auf saubere Stöchiometrie, Einheitenkontrolle und die Unterscheidung zwischen **Gleichgewichtszuständen** ($K_L$, $K_s$, $Q=K$) und **kinetischen Faktoren** (Übergangszustand, Lösungsmittel, Aktivierungsenergie).

## Lernziele (SMK-Richtlinien)

Nach dem Durcharbeiten dieses Kapitels kannst du:

- [ ] Organische Verbindungen mit mehreren funktionellen Gruppen korrekt nach **IUPAC-Prioritätsregeln** benennen und aus Namen Strukturformeln ableiten.
- [ ] **Stereoisomere** anhand der CIP-Prioritätsregeln eindeutig als $E/Z$ (Doppelbindungen) bzw. $R/S$ (Chiralitätszentren) klassifizieren.
- [ ] Die Mechanismen der **radikalischen Substitution ($S_R$)**, der **elektrophilen Addition ($A_E$)** inkl. Markovnikov-Regel sowie der **nucleophilen Substitution ($S_N1$ vs. $S_N2$)** schrittweise formulieren und stereochemisch begründen.
- [ ] **Fischer-Veresterung** und **alkalische Verseifung** mechanistisch und thermodynamisch vergleichen.
- [ ] Aus dem **Löslichkeitsprodukt $K_L$** die molare Löslichkeit $s$ (auch mit gleichionigem Zusatz) berechnen und über das Ionenprodukt $Q$ Fällungen vorhersagen.
- [ ] Den pH-Wert von **Pufferlösungen** mit der Henderson-Hasselbalch-Gleichung bestimmen, pH-Änderungen nach Säure-/Basezugabe berechnen und **Titrationskurven** (Äquivalenz- und Halbäquivalenzpunkt) auswerten.
- [ ] Mithilfe der **Faraday-Gesetze** abgeschiedene Stoffmengen und Massen bei der Elektrolyse berechnen.
- [ ] Mit der **Nernst-Gleichung** Zellspannungen von Konzentrationsketten sowie die **pH-Abhängigkeit von Redoxpotentialen** quantitativ bestimmen.

---

## 1. IUPAC-Nomenklatur und Stereochemie

Die IUPAC-Nomenklatur stellt sicher, dass jede organische Struktur genau einen eindeutigen Namen trägt. Die grösste Fehlerquelle an Prüfungen ist die falsche Wahl der **Stammkette** oder der **Hauptfunktion** bei multifunktionellen Molekülen.

### 1.1 Prioritätentabelle funktioneller Gruppen

Enthält ein Molekül mehrere funktionelle Gruppen, bestimmt die Gruppe mit der **höchsten Priorität** das **Suffix** (Nachsilbe) und die Nummerierungsrichtung (kleinstmöglicher Lokant). Alle übrigen Gruppen werden als **Präfix** (Vorsilbe) in alphabetischer Reihenfolge vorangestellt.

| Priorität | Stoffklasse | Funktionelle Gruppe | Präfix (Nebenfunktion) | Suffix (Hauptfunktion) |
| :--- | :--- | :--- | :--- | :--- |
| 1 (höchste) | Carbonsäure | $-\text{COOH}$ | Carboxy- | -säure |
| 2 | Ester | $-\text{COOR}$ | Alkoxycarbonyl- | -yl ...-oat |
| 3 | Amid | $-\text{CONH}_2$ | Carbamoyl- | -amid |
| 4 | Aldehyd | $-\text{CHO}$ | Formyl- / Oxo- | -al |
| 5 | Keton | $>\text{C=O}$ | Oxo- | -on |
| 6 | Alkohol | $-\text{OH}$ | Hydroxy- | -ol |
| 7 | Amin | $-\text{NH}_2$ | Amino- | -amin |
| 8 | Alken | $>\text{C=C}<$ | Alkenyl- | -en |
| 9 | Alkin | $-\text{C}\equiv\text{C}-$ | Alkinyl- | -in |
| 10 (tiefste) | Halogenalkan | $-\text{F,-Cl,-Br,-I}$ | Fluor-, Chlor-, Brom-, Iod- | *(nur Präfix)* |

> [!warning] Prüfungsfalle: C-Atom der Hauptfunktion mitzählen!
> Bei **Carbonsäuren** ($-\text{COOH}$), **Aldehyden** ($-\text{CHO}$), **Estern** ($-\text{COOR}$) und **Amiden** ($-\text{CONH}_2$) gehört das Carbonyl-C-Atom **immer** zur längsten Stammkette und erhält die Nummer **1**. Ein 3-C-Aldehyd ist daher **Propanal**, nicht *Propancarbonal*. Bei Substituenten wie $-\text{OH}$ oder $-\text{NH}_2$ zählt dagegen nur die C-Kette, an der sie hängen.

### 1.2 Systematischer Benennungs-Algorithmus

```mermaid
flowchart TD
    A["1. Hauptfunktion bestimmen<br/>(höchste Priorität = Suffix)"] --> B["2. Längste Stammkette wählen<br/>(muss Hauptfunktion und<br/>möglichst viele Mehrfachbindungen enthalten)"]
    B --> C["3. Nummerierung festlegen<br/>(kleinster Lokant für Hauptfunktion,<br/>dann Mehrfachbindungen, dann Substituenten)"]
    C --> D["4. Substituenten und Präfixe<br/>(alphabetisch ordnen;<br/>di-, tri-, tetra- ignorieren)"]
    D --> E["5. Stereodeskriptoren voranstellen<br/>(E/Z bzw. R/S)"]
```

### 1.3 Übersicht der wichtigsten Stoffklassen

- **Alkane ($\text{C}_n\text{H}_{2n+2}$):** Gesättigte Kohlenwasserstoffe mit Suffix *-an* (z. B. *2,3-Dimethylbutan*). Bei Cycloalkanen wird *Cyclo-* vorangestellt.
- **Alkene ($\text{C}_n\text{H}_{2n}$) & Alkine ($\text{C}_n\text{H}_{2n-2}$):** Ungesättigte Kohlenwasserstoffe mit Doppelbindung (*-en*) oder Dreifachbindung (*-in*). Der Lokant steht direkt vor dem Suffix (z. B. *But-2-en*, *Pent-1-in*).
- **Aromaten:** Abgeleitet vom **Benzol** ($\text{C}_6\text{H}_6$). Bei Zweifachsubstitution verwendet man Lokanten (1,2- = *ortho*, 1,3- = *meta*, 1,4- = *para*), z. B. *1-Brom-4-nitrobenzol* oder *Toluol* (Methylbenzol).
- **Halogenalkane:** Halogene haben keine Suffix-Priorität und stehen stets als Präfix (z. B. *2-Chlorpropan*).
- **Alkohole, Aldehyde, Ketone:** Primäre, sekundäre und tertiäre Alkohole (*Butan-2-ol*). Aldehyde tragen die Carbonylgruppe stets endständig (*3-Methylbutanal*), Ketone innenständig (*Pentan-2-on*).
- **Carbonsäuren, Ester, Amine, Amide:**
  - *Carbonsäuren:* *2-Hydroxypropansäure* (Milchsäure).
  - *Ester:* Bestehen aus **Alkoholteil** (-yl) + **Säureteil** (-oat), z. B. *Ethylethanoat* (Essigsäureethylester, $\text{CH}_3\text{COOCH}_2\text{CH}_3$).
  - *Amine:* Werden als *-amin* benannt; Substituenten am Stickstoff erhalten den Lokanten $N-$ (z. B. *$N$-Methylethanamin*).
  - *Amide:* Abgeleitet von Carbonsäuren (*Propanamid*, *$N$-Ethylbutanamid*).

> [!tip] Alphabetische Ordnung bei Präfixen
> Die Vorsilben **di-, tri-, tetra-** sowie **sec-** und **tert-** werden bei der alphabetischen Sortierung **nicht** berücksichtigt. **iso-** und **cyclo-** zählen hingegen mit! Beispiel: **3-Ethyl-2,2-dimethylhexan** (*E* vor *M*, nicht *E* vor *D*).

### 1.4 Stereochemie: $E/Z$- und $R/S$-Grundprinzipien (CIP-Regeln)

Die **Cahn-Ingold-Prelog-Regeln (CIP)** weisen jedem Substituenten an einer Doppelbindung oder einem Chiralitätszentrum eindeutig eine Priorität (1 = höchste) zu:

1. **Ordnungszahl $Z$ entscheidet:** Das direkt gebundene Atom mit der höheren Ordnungszahl $Z$ erhält die höhere Priorität ($\text{I}>\text{Br}>\text{Cl}>\text{S}>\text{O}>\text{N}>\text{C}>\text{H}$).
2. **Bei Gleichstand weitergehen:** Ist das erste Atom identisch (z. B. zwei C-Atome), vergleicht man die daran gebundenen Atome in absteigender Reihenfolge der Ordnungszahl.
3. **Mehrfachbindungen zählen mehrfach:** Eine $\text{C=O}$-Gruppe zählt wie ein C-Atom, das an zwei O-Atome einfach gebunden ist; eine $\text{C}\equiv\text{N}$-Gruppe wie drei N-Atome.

- **$E/Z$-Nomenklatur bei Alkenen:** Betrachte an beiden $\text{sp}^2$-C-Atomen der Doppelbindung jeweils den Substituenten mit Priorität 1. Stehen beide auf der **gleichen Seite** $\rightarrow$ **$Z$** (*zusammen*). Stehen sie auf **entgegengesetzten Seiten** $\rightarrow$ **$E$** (*entgegen*).
- **$R/S$-Nomenklatur an Chiralitätszentren:** Ein C-Atom mit vier verschiedenen Substituenten ist chiral. Ordne die Prioritäten $1\to 4$ zu. Blicke so auf das Molekül, dass die Gruppe mit der **tiefsten Priorität (4) nach hinten** (weg vom Betrachter) zeigt. Verläuft der Weg $1\to 2\to 3$ im **Uhrzeigersinn**, ist die Konfiguration **$R$** (*rectus*); verläuft er im **Gegenuhrzeigersinn**, ist sie **$S$** (*sinister*).

> [!example] Durchgerechnetes Beispiel: IUPAC & $R/S$
> Benenne die Verbindung $\text{HOOC–CH(OH)–CH}_2\text{–CH}_3$ (Substituent $-\text{OH}$ steht nach vorne auf einem Keil, $-\text{H}$ nach hinten gestrichelt):
> 1. **Hauptfunktion:** $-\text{COOH}$ (Priorität 1) $\rightarrow$ Suffix *-säure*.
> 2. **Stammkette:** 4 C-Atome $\rightarrow$ *Butansäure*. C-1 ist das $-\text{COOH}$-Kohlenstoffatom.
> 3. **Nebenfunktion:** $-\text{OH}$ an C-2 $\rightarrow$ Präfix *2-Hydroxy-*.
> 4. **CIP-Prioritäten an C-2:**
>    - Prio 1: $-\text{OH}$ (O, $Z=8$)
>    - Prio 2: $-\text{COOH}$ (C gebunden an O, O, O)
>    - Prio 3: $-\text{CH}_2\text{CH}_3$ (C gebunden an C, H, H)
>    - Prio 4: $-\text{H}$ (H, $Z=1$, zeigt nach hinten)
> 5. **Drehrichtung:** $1\to 2\to 3$ verläuft im Uhrzeigersinn (je nach räumlicher Zeichnung). Ergebnis: **$(R)$-2-Hydroxybutansäure**.

---

## 2. Organische Reaktionsmechanismen

Reaktionsmechanismen beschreiben den tatsächlichen Weg einer chemischen Reaktion mit allen Elektronenverschiebungen (gekrümmte Pfeile), Zwischenstufen und Übergangszuständen.

### 2.1 Radikalische Substitution ($S_R$)

Die **radikalische Substitution ($S_R$)** ist die charakteristische Reaktion gesättigter Alkane mit Halogenen (z. B. $\text{Cl}_2$, $\text{Br}_2$) unter Energiezufuhr (UV-Licht $h\nu$ oder Wärme). Die Bindungsspaltung erfolgt **homolytisch** (jedes Atom behält ein Bindungselektron).

Am Beispiel der Chlorierung von Methan ($\text{CH}_4+\text{Cl}_2 \xrightarrow{h\nu} \text{CH}_3\text{Cl}+\text{HCl}$):

1. **Kettenstart (Initiation):** Photolytische homolytische Spaltung des Halogenmoleküls:
   $$\text{Cl–Cl} \xrightarrow{h\nu} 2\;\text{Cl}\cdot $$
2. **Kettenfortpflanzung (Propagation):** In zwei sich wiederholenden Teilschritten werden immer neue Radikale gebildet:
   $$\text{CH}_4+\text{Cl}\cdot\longrightarrow \cdot \text{CH}_3+\text{HCl}$$
   $$\cdot \text{CH}_3+\text{Cl–Cl}\longrightarrow \text{CH}_3\text{Cl}+\text{Cl}\cdot $$
3. **Kettenabbruch (Termination):** Zwei Radikale kombinieren zu einem stabilen Molekül:
   $$\text{Cl}\cdot +\text{Cl}\cdot\longrightarrow \text{Cl}_2$$
   $$\cdot \text{CH}_3+\text{Cl}\cdot\longrightarrow \text{CH}_3\text{Cl}$$
   $$\cdot \text{CH}_3+\cdot \text{CH}_3\longrightarrow \text{C}_2\text{H}_6$$

> [!info] Regioselektivität und Radikalstabilität
> Die Stabilität von Alkylradikalen nimmt in der Reihenfolge **tertiär ($3^\circ$) > sekundär ($2^\circ$) > primär ($1^\circ$) > Methyl** zu (Hyperkonjugation und +I-Effekt). Während Chlor sehr reaktiv und wenig selektiv reagiert, greift Brom bevorzugt an jenem C-Atom an, das das stabilste (tertiäre oder sekundäre) Radikal bildet.

### 2.2 Elektrophile Addition ($A_E$)

Alkene besitzen eine elektronenreiche $\pi$-Bindung, die von **Elektrophilen** (elektronenarmen Teilchen) angegriffen wird. Typische Beispiele sind die Bromierung und die Hydrohalogenierung ($\text{HBr}$, $\text{HCl}$).

- **Bromierung von Alkenen (z. B. Ethen + $\text{Br}_2$):**
  1. Das unpolare $\text{Br}_2$-Molekül wird durch die $\pi$-Elektronenwolke polarisiert ($\text{Br}^{\delta+}\text{–Br}^{\delta-}$).
  2. Bildung eines cyclischen **Bromonium-Ions** (Zwischenstufe) unter Abspaltung von $\text{Br}^-$.
  3. Rückseitenangriff des Nucleophils $\text{Br}^-$ führt zur stereoselektiven ***anti*-Addition** (Produkt: *1,2-Dibromethan*).
- **Hydrohalogenierung & Markovnikov-Regel (z. B. Propen + $\text{HBr}$):**
  1. Die $\pi$-Bindung greift das Proton ($\text{H}^{\delta+}$) von $\text{HBr}$ an. Es entsteht ein **Carbokation**.
  2. Das Nucleophil $\text{Br}^-$ lagert sich an das positiv geladene C-Atom an.

> [!warning] Markovnikov-Regel (mechanistisch begründet!)
> Bei der Addition eines unsymmetrischen Reagenzes ($\text{H–X}$) an ein unsymmetrisches Alken wird das **$\text{H}$-Atom an das C-Atom mit den bereits meisten $\text{H}$-Atomen** gebunden. Grund: Dadurch entsteht das energetisch stabilere, höher substituierte **Carbokation** ($3^\circ>2^\circ>1^\circ$), das über +I-Effekt und Hyperkonjugation besser stabilisiert wird. Bei Propen entsteht somit **2-Brompropan** (Hauptprodukt), nicht 1-Brompropan.

### 2.3 Nucleophile Substitution: $S_N1$ vs. $S_N2$

Bei Halogenalkanen ($\text{R–X}$) greift ein **Nucleophil** ($\text{Nu}^-$) das partiell positiv geladene C-Atom an und verdrängt die **Abgangsgruppe** ($\text{X}^-$). Je nach Substrat und Reaktionsbedingungen verläuft der Mechanismus **unimolekular ($S_N1$)** oder **bimolekular ($S_N2$)**.

```mermaid
flowchart LR
    subgraph SN2["S_N2 (einstufig, konzertiert)"]
        A1["Nu⁻ + R–X"] --> B1["Übergangszustand<br/>[Nu···C···X]⁻<br/>(pentakoordiniert)"]
        B1 --> C1["Nu–R + X⁻<br/>(Walden-Inversion)"]
    end
    subgraph SN1["S_N1 (zweistufig, Carbokation)"]
        A2["R–X"] -->|"langsam (geschwindigkeitsbestimmend)"| B2["R⁺ (planar) + X⁻"]
        B2 -->|"schnell (+ Nu⁻)"| C2["R–Nu + Nu–R<br/>(Racemat)"]
    end
```

| Merkmal | $S_N1$ (unimolekular) | $S_N2$ (bimolekular) |
| :--- | :--- | :--- |
| **Stufenanzahl** | Zweistufig (über planares Carbokation) | Einstufig (konzertiert, über Übergangszustand) |
| **Geschwindigkeitsgesetz** | $v=k\cdot [\text{R–X}]$ (1. Ordnung) | $v=k\cdot [\text{R–X}]\cdot [\text{Nu}^-]$ (2. Ordnung) |
| **Bevorzugtes Substrat** | **Tertiär ($3^\circ$)** > sekundär ($2^\circ$) | **Methyl** > **primär ($1^\circ$)** > sekundär ($2^\circ$) |
| **Grund für Substratwahl** | Stabilisierung des Carbokations (+I-Effekt) | Geringe sterische Hinderung beim Rückseitenangriff |
| **Nucleophil** | Schwaches Nucleophil genügt (z. B. $\text{H}_2\text{O}$) | Starkes Nucleophil nötig (z. B. $\text{OH}^-$, $\text{CN}^-$) |
| **Lösungsmittel** | **Polar-protisch** (z. B. $\text{H}_2\text{O}$, Ethanol; stabilisiert Ionen) | **Polar-aprotisch** (z. B. Aceton, DMSO; solvatisiert $\text{Nu}^-$ nicht) |
| **Stereochemie** | **Racemisierung** (Angriff von beiden Seiten des planaren $R^+$) | **Walden-Inversion** (100 % Umkehrung der Konfiguration) |

> [!tip] Schnellentscheidung an der Prüfung
> Ein **tertiäres** Halogenalkan geht praktisch **nie** eine $S_N2$-Reaktion ein (sterische Blockade). Ein **primäres** Halogenalkan bildet **nie** ein freies Carbokation ($S_N1$ zu instabil). Nur bei **sekundären** Halogenalkanen entscheiden Nucleophil und Lösungsmittel!

### 2.4 Fischer-Veresterung und alkalische Verseifung

Carbonsäuren und Alkohole reagieren unter saurer Katalyse zu Estern und Wasser (**Fischer-Veresterung**):

$$\text{R–COOH}+\text{R'–OH} \xrightleftharpoons{\;\text{H}^+\;} \text{R–COOR'}+\text{H}_2\text{O}$$

1. **Aktivierung:** Protonierung des Carbonyl-Sauerstoffs macht das Carbonyl-C-Atom elektrophiler.
2. **Nucleophiler Angriff:** Der Alkohol greift an; es entsteht eine tetraedrische Zwischenstufe.
3. **Protonentransfer & Wasserabspaltung:** Eine $-\text{OH}$-Gruppe wird protoniert und als $\text{H}_2\text{O}$ abgespalten.
4. **Deprotonierung:** Rückbildung des Katalysators $\text{H}^+$ liefert den Ester.

Da die Veresterung eine **Gleichgewichtsreaktion** ($K \approx 4$) ist, erhöht man die Ausbeute nach Le Chatelier durch **Überschuss** eines Edukts oder **kontinuierlichen Wasserentzug**.

Die **alkalische Verseifung** (Esterspaltung mit $\text{NaOH}$) verläuft hingegen **irreversibel**:

$$\text{R–COOR'}+\text{OH}^-\longrightarrow \text{R–COO}^-+\text{R'–OH}$$

Obwohl der erste Schritt (nucleophiler Angriff von $\text{OH}^-$) umkehrbar ist, deprotoniert das entstandene Alkoholat ($\text{R'O}^-$) die gebildete Carbonsäure sofort irreversibel zum mesomeriestabilisierten **Carboxylat-Anion** ($\text{R–COO}^-$). Dadurch wird das Gleichgewicht vollständig auf die Produktseite gezogen.

---

## 3. Löslichkeitsprodukt und Fällungsgleichgewichte

Schwerlösliche Salze lösen sich in Wasser zwar nur in sehr geringen Mengen, stehen aber dennoch in einem dynamischen Gleichgewicht zwischen Bodenkörper (fest) und gelösten Ionen.

### 3.1 Definition von $K_L$ und molare Löslichkeit $s$

Für ein schwerlösliches Salz $\text{A}_x\text{B}_y(\text{s})\rightleftharpoons x\,\text{A}^{y+}(\text{aq})+y\,\text{B}^{x-}(\text{aq})$ gilt das **Löslichkeitsprodukt $K_L$** (Konstante bei gegebener Temperatur):

$$K_L=[\text{A}^{y+}]^x\cdot [\text{B}^{x-}]^y$$

Die feste Phase $\text{A}_x\text{B}_y(\text{s})$ hat eine konstante Aktivität und tritt im Massenwirkungsgesetz **nicht** auf. Bezeichnet $s$ die **molare Löslichkeit** (in $\text{mol}\cdot \text{L}^{-1}$), so hängt $K_L$ entscheidend von der Stöchiometrie ab:

| Salztyp | Beispiel | Dissoziationsgleichgewicht | Ionenkonzentrationen | Beziehung $K_L(s)$ | Molare Löslichkeit $s$ |
| :--- | :--- | :--- | :--- | :--- | :--- |
| $\text{AB}$ | $\text{AgCl}$ | $\text{AgCl}\rightleftharpoons \text{Ag}^++\text{Cl}^-$ | $[\text{Ag}^+]=s$, $[\text{Cl}^-]=s$ | $K_L=s^2$ | $s=\sqrt{K_L}$ |
| $\text{AB}_2$ / $\text{A}_2\text{B}$ | $\text{PbI}_2$ | $\text{PbI}_2\rightleftharpoons \text{Pb}^{2+}+2\,\text{I}^-$ | $[\text{Pb}^{2+}]=s$, $[\text{I}^-]=2s$ | $K_L=s\cdot (2s)^2=4s^3$ | $s=\sqrt[3]{\dfrac{K_L}{4}}$ |
| $\text{AB}_3$ / $\text{A}_3\text{B}$ | $\text{Fe(OH)}_3$ | $\text{Fe(OH)}_3\rightleftharpoons \text{Fe}^{3+}+3\,\text{OH}^-$ | $[\text{Fe}^{3+}]=s$, $[\text{OH}^-]=3s$ | $K_L=s\cdot (3s)^3=27s^4$ | $s=\sqrt[4]{\dfrac{K_L}{27}}$ |
| $\text{A}_3\text{B}_2$ | $\text{Ca}_3(\text{PO}_4)_2$ | $\text{Ca}_3(\text{PO}_4)_2\rightleftharpoons 3\,\text{Ca}^{2+}+2\,\text{PO}_4^{3-}$ | $[\text{Ca}^{2+}]=3s$, $[\text{PO}_4^{3-}]=2s$ | $K_L=(3s)^3(2s)^2=108s^5$ | $s=\sqrt[5]{\dfrac{K_L}{108}}$ |

### 3.2 Fällungsbedingung mit dem Ionenprodukt $Q$

Mischt man zwei Lösungen mit beliebigen Ausgangskonzentrationen, berechnet man zunächst das **Ionenprodukt $Q$** (analog zu $K_L$, aber mit aktuellen Konzentrationen nach dem Mischen!):

- **$Q<K_L$:** Die Lösung ist **ungesättigt** $\rightarrow$ kein Niederschlag (weiteres Salz kann sich lösen).
- **$Q=K_L$:** Die Lösung ist genau **gesättigt** $\rightarrow$ dynamisches Gleichgewicht.
- **$Q>K_L$:** Die Lösung ist **übersättigt** $\rightarrow$ es fällt ein **Niederschlag** aus, bis wieder $Q=K_L$ gilt.

> [!warning] Prüfungsfalle: Verdünnungseffekt beim Mischen!
> Werden $100\,\text{mL}$ Lösung A mit $100\,\text{mL}$ Lösung B gemischt, verdoppelt sich das Gesamtvolumen auf $200\,\text{mL}$ — alle Konzentrationen **halbieren** sich vor dem Einsetzen in $Q$! Ausserdem wird beim Typ $\text{AB}_2$ der Faktor $2$ bei $2s$ sowohl innerhalb der Klammer als auch im Exponenten berücksichtigt: $(2s)^2=4s^2$, nicht $2s^2$.

### 3.3 Gleichioniger Zusatz

Wird zu einer gesättigten Lösung eines schwerlöslichen Salzes ein leichtlösliches Salz mit einem **gemeinsamen Ion** gegeben (z. B. $\text{NaCl}$ zu $\text{AgCl}$), verschiebt sich das Gleichgewicht nach dem **Prinzip von Le Chatelier** nach links (Richtung Bodenkörper). Die Löslichkeit $s$ sinkt drastisch.

> [!example] Durchgerechnetes Beispiel: $\text{AgCl}$ in reinem Wasser vs. in $0{,}10\,\text{M}$ $\text{NaCl}$
> Gegeben: $K_L(\text{AgCl})=1{,}8\cdot 10^{-10}\,\text{mol}^2\cdot \text{L}^{-2}$.
> 1. **In reinem Wasser:**
>    $$s=\sqrt{K_L}=\sqrt{1{,}8\cdot 10^{-10}}=1{,}34\cdot 10^{-5}\,\text{mol}\cdot \text{L}^{-1}$$
> 2. **In $0{,}10\,\text{mol}\cdot \text{L}^{-1}$ $\text{NaCl}$-Lösung:**
>    Die Chloridkonzentration ist $[\text{Cl}^-]=0{,}10+s \approx 0{,}10\,\text{mol}\cdot \text{L}^{-1}$ (da $s \ll 0{,}10$).
>    $$s'=[\text{Ag}^+]=\frac{K_L}{[\text{Cl}^-]}=\frac{1{,}8\cdot 10^{-10}}{0{,}10}=1{,}8\cdot 10^{-9}\,\text{mol}\cdot \text{L}^{-1}$$
>    Die Löslichkeit sinkt durch den gleichionigen Zusatz um den Faktor **7400**!

---

## 4. Pufferlösungen, Henderson-Hasselbalch und Titrationskurven

Eine **Pufferlösung** besteht aus einer **schwachen Säure ($\text{HA}$)** und ihrer **konjugierten Base ($\text{A}^-$)** in vergleichbarer Konzentration (oder einer schwachen Base und ihrer konjugierten Säure). Sie fängt zugesetzte $\text{H}_3\text{O}^+$- oder $\text{OH}^-$-Ionen ab, sodass der pH-Wert nahezu konstant bleibt.

### 4.1 Die Henderson-Hasselbalch-Gleichung

Aus dem Protolysegleichgewicht $\text{HA}+\text{H}_2\text{O}\rightleftharpoons \text{H}_3\text{O}^++\text{A}^-$ folgt $K_s=\frac{[\text{H}_3\text{O}^+]\cdot [\text{A}^-]}{[\text{HA}]}$. Nach Logarithmieren erhält man die **Henderson-Hasselbalch-Gleichung**:

$$\text{pH}=\text{p}K_s+\lg\left(\frac{[\text{A}^-]}{[\text{HA}]}\right)=\text{p}K_s+\lg\left(\frac{n(\text{A}^-)}{n(\text{HA})}\right)$$

Da sich Säure und konjugierte Base im **selben Lösungsvolumen $V$** befinden, kürzt sich $V$ weg — man kann direkt mit Stoffmengen $n$ rechnen!

- **Optimaler Pufferbereich:** Ein Puffer wirkt optimal im Bereich $\text{pH}=\text{p}K_s \pm 1$ (dies entspricht einem Konzentrationsverhältnis $[\text{A}^-]/[\text{HA}]$ zwischen $1:10$ und $10:1$).
- **Pufferkapazität:** Die Stoffmenge an starker Säure oder Base (in $\text{mol}\cdot \text{L}^{-1}$), die nötig ist, um den pH-Wert um genau $1$ Einheit zu ändern. Sie ist **maximal**, wenn $[\text{A}^-]=[\text{HA}]$ (d. h. $\text{pH}=\text{p}K_s$), und steigt mit der **Gesamtkonzentration** $c(\text{HA})+c(\text{A}^-)$.

### 4.2 pH-Änderung nach Zugabe starker Säure oder Base

Gehe immer in zwei streng getrennten Schritten vor:
1. **Stöchiometrischer Schritt (vollständige Reaktion):**
   - Zugabe von $n(\text{H}_3\text{O}^+)$: $\text{A}^-+\text{H}_3\text{O}^+\longrightarrow \text{HA}+\text{H}_2\text{O}$
     $$n_{\text{neu}}(\text{A}^-)=n_0(\text{A}^-)-n(\text{H}_3\text{O}^+), \qquad n_{\text{neu}}(\text{HA})=n_0(\text{HA})+n(\text{H}_3\text{O}^+)$$
   - Zugabe von $n(\text{OH}^-)$: $\text{HA}+\text{OH}^-\longrightarrow \text{A}^-+\text{H}_2\text{O}$
     $$n_{\text{neu}}(\text{HA})=n_0(\text{HA})-n(\text{OH}^-), \qquad n_{\text{neu}}(\text{A}^-)=n_0(\text{A}^-)+n(\text{OH}^-)$$
2. **Gleichgewichtsschritt:** Die neuen Stoffmengen in die Henderson-Hasselbalch-Gleichung einsetzen.

> [!example] Durchgerechnetes Beispiel: Acetat-Puffer nach Säurezugabe
> $1{,}0\,\text{L}$ Acetat-Puffer enthält $0{,}20\,\text{mol}$ $\text{CH}_3\text{COOH}$ ($\text{p}K_s=4{,}76$) und $0{,}20\,\text{mol}$ $\text{CH}_3\text{COO}^-$. Wie hoch ist der pH-Wert vor und nach Zugabe von $0{,}05\,\text{mol}$ $\text{HCl}$?
> - **Vor Zugabe:** $\text{pH}_0=4{,}76+\lg\left(\frac{0{,}20}{0{,}20}\right)=4{,}76$.
> - **Nach Zugabe von $0{,}05\,\text{mol}$ $\text{HCl}$:**
>   $$n(\text{CH}_3\text{COO}^-)=0{,}20-0{,}05=0{,}15\,\text{mol}, \qquad n(\text{CH}_3\text{COOH})=0{,}20+0{,}05=0{,}25\,\text{mol}$$
>   $$\text{pH}_1=4{,}76+\lg\left(\frac{0{,}15}{0{,}25}\right)=4{,}76-0{,}22=\mathbf{4{,}54}$$
>   *(Vergleich: In reinem Wasser hätte dieselbe Menge $\text{HCl}$ den pH auf $1{,}30$ gesenkt!)*

### 4.3 Titrationskurven: Halbäquivalenz- und Äquivalenzpunkt

Bei der Titration einer **schwachen Säure ($\text{HA}$)** mit einer **starken Base ($\text{NaOH}$)** zeigen zwei Punkte charakteristische Eigenschaften:

| Charakteristischer Punkt | Bedeutung / Zustand | Berechnung des pH-Werts |
| :--- | :--- | :--- |
| **Startpunkt ($V=0$)** | Reine schwache Säure | $\text{pH}=\frac{1}{2}(\text{p}K_s-\lg c_0)$ |
| **Halbäquivalenzpunkt (HÄP)** | Genau $50\,\%$ der Säure neutralisiert ($n(\text{HA})=n(\text{A}^-)$) | **$\text{pH}=\text{p}K_s$** (flachster Kurvenverlauf, max. Pufferwirkung) |
| **Äquivalenzpunkt (ÄP)** | $100\,\%$ neutralisiert ($n(\text{OH}^-)=n_0(\text{HA})$); es liegt nur die schwache Base $\text{A}^-$ vor | **$\text{pH}>7$** (schwach basisch!): $\text{pOH}=\frac{1}{2}(\text{p}K_b-\lg c(\text{A}^-))$ |
| **Nach dem ÄP** | Überschuss an starker Base $\text{OH}^-$ | $\text{pOH}=-\lg\left(\frac{n_{\text{Überschuss}}(\text{OH}^-)}{V_{\text{gesamt}}}\right)$ |

> [!warning] Prüfungsfalle: Äquivalenzpunkt $\neq$ Neutralpunkt!
> Nur bei der Titration **starke Säure + starke Base** liegt der Äquivalenzpunkt genau bei $\text{pH}=7$. Bei **schwache Säure + starke Base** liegt er im **basischen** Bereich ($\text{pH}>7$), weshalb ein geeigneter Indikator wie **Phenolphthalein** (Umschlag $8{,}2$–$10{,}0$) statt Methylrot gewählt werden muss.

---

## 5. Quantitative Elektrochemie: Faraday-Gesetze und Nernst-Gleichung

### 5.1 Die Faraday-Gesetze (Elektrolyse)

Bei einer Elektrolyse erzwingt eine externe Gleichspannung eine Redoxreaktion. Die geflossene elektrische Ladung $Q$ bestimmt direkt die umgesetzte Stoffmenge an Elektronen $n(\text{e}^-)$ und damit die Masse $m$ des abgeschiedenen Stoffes:

$$Q=I\cdot t, \qquad n(\text{e}^-)=\frac{Q}{F}, \qquad m=\frac{M\cdot I\cdot t}{z\cdot F}$$

- $I$: Stromstärke in Ampere ($\text{A}=\text{C}\cdot \text{s}^{-1}$)
- $t$: Zeit in **Sekunden** ($\text{s}$)
- $F$: **Faraday-Konstante** ($F=96\,485\,\text{C}\cdot \text{mol}^{-1}$)
- $M$: molare Masse in $\text{g}\cdot \text{mol}^{-1}$
- $z$: Anzahl der übertragenen Elektronen pro Formeleinheit (z. B. $z=2$ für $\text{Cu}^{2+}+2\,\text{e}^-\to \text{Cu}$)

> [!example] Durchgerechnetes Beispiel: Kupfer-Elektrolyse
> Eine $\text{CuSO}_4$-Lösung wird $30\,\text{min}$ lang mit $I=2{,}5\,\text{A}$ elektrolysiert. Wie viel Kupfer ($M=63{,}55\,\text{g}\cdot \text{mol}^{-1}$) wird an der Kathode abgeschieden?
> 1. **Zeit in Sekunden:** $t=30\cdot 60\,\text{s}=1800\,\text{s}$.
> 2. **Reduktionsgleichung:** $\text{Cu}^{2+}+2\,\text{e}^-\longrightarrow \text{Cu}\implies z=2$.
> 3. **Masse:**
>    $$m=\frac{63{,}55\,\text{g}\cdot \text{mol}^{-1}\cdot 2{,}5\,\text{A}\cdot 1800\,\text{s}}{2\cdot 96\,485\,\text{C}\cdot \text{mol}^{-1}}=\mathbf{1{,}48\,\text{g}\;\text{Cu}}$$

### 5.2 Die Nernst-Gleichung

Standardpotentiale $E^\circ$ gelten nur unter Standardbedingungen ($T=298{,}15\,\text{K}$, $p=1\,\text{bar}$, $c=1\,\text{mol}\cdot \text{L}^{-1}$). Für beliebige Konzentrationen berechnet man das Halbzellenpotential mit der **Nernst-Gleichung**:

$$E=E^\circ+\frac{R\cdot T}{z\cdot F}\cdot \ln\left(\frac{[\text{Ox}]^{\nu_{\text{Ox}}}}{[\text{Red}]^{\nu_{\text{Red}}}}\right) \xrightarrow{25\,^\circ\text{C}} E=E^\circ+\frac{0{,}059\,\text{V}}{z}\cdot \lg\left(\frac{[\text{Ox}]^{\nu_{\text{Ox}}}}{[\text{Red}]^{\nu_{\text{Red}}}}\right)$$

Dabei gilt: **Reine Feststoffe** (Metalle wie $\text{Cu}(\text{s})$) und **reine Flüssigkeiten** ($\text{H}_2\text{O}$) erhalten den Wert $1$ und erscheinen nicht im Logarithmus.

### 5.3 Konzentrationsketten

Eine **Konzentrationskette** besteht aus zwei chemisch identischen Halbzellen mit **unterschiedlichen Ionenkonzentrationen** ($E^\circ_{\text{Kathode}}=E^\circ_{\text{Anode}}$). Die Triebkraft entsteht allein durch den Konzentrationsausgleich:

- Die **verdünntere** Halbzelle hat das niedrigere Potential und bildet die **Anode** (Oxidation: Konzentration steigt).
- Die **konzentriertere** Halbzelle hat das höhere Potential und bildet die **Kathode** (Reduktion: Konzentration sinkt).
- Zellspannung (z. B. $\text{Ag}^+/\text{Ag}$ mit $z=1$ oder $\text{Cu}^{2+}/\text{Cu}$ mit $z=2$):
  $$\Delta E=E_{\text{Kathode}}-E_{\text{Anode}}=\frac{0{,}059\,\text{V}}{z}\cdot \lg\left(\frac{c_{\text{konz}}}{c_{\text{verd}}}\right)$$

### 5.4 pH-Abhängigkeit von Redoxpotentialen

Immer dann, wenn in einer Halbzellengleichung $\text{H}^+$- bzw. $\text{H}_3\text{O}^+$-Ionen vorkommen, hängt das Redoxpotential **direkt vom pH-Wert** ab.

1. **Wasserstoffelektrode:** $2\,\text{H}^++2\,\text{e}^-\rightleftharpoons \text{H}_2(\text{g})$ ($E^\circ=0{,}00\,\text{V}$, $z=2$):
   $$E=0{,}00\,\text{V}+\frac{0{,}059\,\text{V}}{2}\cdot \lg\left(\frac{[\text{H}^+]^2}{p(\text{H}_2)}\right)=-0{,}059\,\text{V}\cdot \text{pH}$$
   Bei $\text{pH}=7$ beträgt das Potential somit $E=-0{,}413\,\text{V}$!

2. **Permanganat-Halbzelle:** $\text{MnO}_4^-+8\,\text{H}^++5\,\text{e}^-\rightleftharpoons \text{Mn}^{2+}+4\,\text{H}_2\text{O}$ ($E^\circ=+1{,}51\,\text{V}$, $z=5$):
   $$E=1{,}51\,\text{V}+\frac{0{,}059\,\text{V}}{5}\cdot \lg\left(\frac{[\text{MnO}_4^-]\cdot [\text{H}^+]^8}{[\text{Mn}^{2+}]}\right)=1{,}51\,\text{V}-\frac{8}{5}\cdot 0{,}059\,\text{V}\cdot \text{pH}+\frac{0{,}059\,\text{V}}{5}\lg\left(\frac{[\text{MnO}_4^-]}{[\text{Mn}^{2+}]}\right)$$
   Pro steigender pH-Einheit sinkt die Oxidationskraft von Permanganat um $0{,}0944\,\text{V}$ — deshalb führt man Permanganat-Titrationen im **stark sauren** Milieu durch!

---

## Übungsaufgaben

Die folgenden 14 Aufgaben steigern sich von **Leicht** (Aufgaben 1–4) über **Mittel** (Aufgaben 5–9) bis auf **Prüfungsniveau** (Aufgaben 10–14). Löse jede Aufgabe zuerst selbstständig, bevor du die Lösung aufklappst.

> [!question] Aufgabe 1 (Leicht — IUPAC-Nomenklatur)
> Benenne die folgenden drei Verbindungen korrekt nach IUPAC:
> a) $\text{CH}_3\text{–CH(Cl)–CH}_2\text{–CH}_2\text{–OH}$
> b) $\text{CH}_3\text{–CH}_2\text{–CO–CH}_3$
> c) $\text{HCOO–CH}_2\text{–CH}_3$

> [!success]- Lösung anzeigen
> a) Hauptfunktion ist $-\text{OH}$ (Suffix *-ol*). Nummerierung von rechts (kleinster Lokant für $-\text{OH}$): **3-Chlorbutan-1-ol**.
> b) Keton mit 4 C-Atomen, Carbonylgruppe an C-2: **Butan-2-on**.
> c) Ester aus Methansäure ($\text{HCOOH}$) und Ethanol ($\text{CH}_3\text{CH}_2\text{OH}$): **Ethylmethanoat** (Ameisensäureethylester).

> [!question] Aufgabe 2 (Leicht — $E/Z$-Stereochemie)
> Bestimme die $E/Z$-Konfiguration von $(?)\text{-1-Brom-1-chlorpropen}$, wenn das Bromatom und die Methylgruppe ($\text{–CH}_3$) auf der **gleichen Seite** der Doppelbindung stehen.

> [!success]- Lösung anzeigen
> - Linkes $\text{sp}^2$-C-Atom: $-\text{Br}$ ($Z=35$) hat höhere Priorität als $-\text{Cl}$ ($Z=17$) $\rightarrow$ Prio 1 ist $-\text{Br}$.
> - Rechtes $\text{sp}^2$-C-Atom: $-\text{CH}_3$ ($Z=6$) hat höhere Priorität als $-\text{H}$ ($Z=1$) $\rightarrow$ Prio 1 ist $-\text{CH}_3$.
> Beide Gruppen mit Priorität 1 stehen auf der gleichen Seite $\rightarrow$ **$(Z)$-1-Brom-1-chlorpropen**.

> [!question] Aufgabe 3 (Leicht — Löslichkeitsprodukt $K_L$)
> Das Löslichkeitsprodukt von Magnesiumhydroxid $\text{Mg(OH)}_2$ beträgt bei $25\,^\circ\text{C}$ $K_L=1{,}8\cdot 10^{-11}\,\text{mol}^3\cdot \text{L}^{-3}$. Berechne die molare Löslichkeit $s$ in reinem Wasser.

> [!success]- Lösung anzeigen
> $\text{Mg(OH)}_2\rightleftharpoons \text{Mg}^{2+}+2\,\text{OH}^-\implies K_L=[\text{Mg}^{2+}]\cdot [\text{OH}^-]^2=s\cdot (2s)^2=4s^3$.
> $$s=\sqrt[3]{\frac{K_L}{4}}=\sqrt[3]{\frac{1{,}8\cdot 10^{-11}}{4}}=\sqrt[3]{4{,}5\cdot 10^{-12}}=\mathbf{1{,}65\cdot 10^{-4}\,\text{mol}\cdot \text{L}^{-1}}$$

> [!question] Aufgabe 4 (Leicht — Faraday-Gesetz)
> Durch eine wässrige $\text{AgNO}_3$-Lösung fliesst $10\,\text{min}$ lang ein Strom von $I=0{,}50\,\text{A}$. Berechne die Masse an abgeschiedenem Silber ($M=107{,}87\,\text{g}\cdot \text{mol}^{-1}$, $z=1$).

> [!success]- Lösung anzeigen
> Zeit in Sekunden: $t=10\cdot 60\,\text{s}=600\,\text{s}$.
> $$m=\frac{M\cdot I\cdot t}{z\cdot F}=\frac{107{,}87\,\text{g}\cdot \text{mol}^{-1}\cdot 0{,}50\,\text{A}\cdot 600\,\text{s}}{1\cdot 96\,485\,\text{C}\cdot \text{mol}^{-1}}=\mathbf{0{,}335\,\text{g}\;\text{Ag}}$$

> [!question] Aufgabe 5 (Mittel — IUPAC multifunktionell)
> Benenne die folgende Verbindung nach IUPAC: $\text{CH}_3\text{–CH(NH}_2\text{)–CH}_2\text{–CO–COOH}$ und begründe die Wahl von Suffix und Nummerierung.

> [!success]- Lösung anzeigen
> - **Hauptfunktion:** $-\text{COOH}$ (Priorität 1) $\rightarrow$ Suffix *-säure*.
> - **Nebenfunktionen:** Carbonylgruppe an C-2 (*Oxo-*) und Aminogruppe an C-4 (*Amino-*).
> - **Stammkette:** 5 C-Atome (Carboxyl-C = C-1) $\rightarrow$ *Pentansäure*.
> - **Alphabetische Ordnung:** *Amino-* vor *Oxo-*.
> Ergebnis: **4-Amino-2-oxopentansäure**.

> [!question] Aufgabe 6 (Mittel — Radikalische Substitution $S_R$)
> Formuliere für die Monobromierung von Propan ($\text{CH}_3\text{–CH}_2\text{–CH}_3+\text{Br}_2 \xrightarrow{h\nu}$) alle drei Teilschritte (Kettenstart, Kettenfortpflanzung, einen Kettenabbruch) und begründe, welches Hauptprodukt entsteht.

> [!success]- Lösung anzeigen
> - **Kettenstart:** $\text{Br–Br} \xrightarrow{h\nu} 2\;\text{Br}\cdot $
> - **Kettenfortpflanzung:**
>   1. $\text{CH}_3\text{–CH}_2\text{–CH}_3+\text{Br}\cdot\longrightarrow \text{CH}_3\text{–}\dot{\text{C}}\text{H–CH}_3+\text{HBr}$
>   2. $\text{CH}_3\text{–}\dot{\text{C}}\text{H–CH}_3+\text{Br}_2\longrightarrow \text{CH}_3\text{–CHBr–CH}_3+\text{Br}\cdot $
> - **Kettenabbruch (Beispiel):** $2\;\text{Br}\cdot\longrightarrow \text{Br}_2$
> - **Hauptprodukt:** **2-Brompropan**, da das sekundäre Propylradikal energetisch stabiler ist als das primäre Radikal (+I-Effekt, Hyperkonjugation) und Brom sehr regioselektiv reagiert.

> [!question] Aufgabe 7 (Mittel — Elektrophile Addition & Markovnikov)
> Zeichne bzw. beschreibe den Mechanismus der Reaktion von **2-Methylpropen** mit $\text{HCl}$. Welches Produkt entsteht hauptsächlich und warum?

> [!success]- Lösung anzeigen
> 1. **Elektrophiler Angriff:** Die $\pi$-Bindung von $(\text{CH}_3)_2\text{C=CH}_2$ greift das $\text{H}^{\delta+}$ von $\text{HCl}$ an. Das H-Atom bindet an das endständige $\text{=CH}_2$-C-Atom, sodass das stabile **tertiäre** Carbokation $(\text{CH}_3)_3\text{C}^+$ entsteht (anstelle eines instabilen primären Carbokations).
> 2. **Nucleophiler Angriff:** Das Chlorid-Ion $\text{Cl}^-$ lagert sich an das positive C-Atom an.
> Hauptprodukt: **2-Chlor-2-methylpropan** (*tert*-Butylchlorid) gemäss der Markovnikov-Regel.

> [!question] Aufgabe 8 (Mittel — Fällungsbedingung mit $Q$)
> Es werden $50\,\text{mL}$ einer $\text{Pb(NO}_3)_2$-Lösung ($c=2{,}0\cdot 10^{-3}\,\text{mol}\cdot \text{L}^{-1}$) mit $50\,\text{mL}$ einer $\text{KI}$-Lösung ($c=4{,}0\cdot 10^{-3}\,\text{mol}\cdot \text{L}^{-1}$) gemischt. Fällt ein Niederschlag von $\text{PbI}_2$ aus? ($K_L(\text{PbI}_2)=1{,}4\cdot 10^{-8}\,\text{mol}^3\cdot \text{L}^{-3}$)

> [!success]- Lösung anzeigen
> 1. **Konzentrationen nach dem Mischen** (Gesamtvolumen verdoppelt sich auf $100\,\text{mL}$!):
>    $[\text{Pb}^{2+}]=1{,}0\cdot 10^{-3}\,\text{mol}\cdot \text{L}^{-1}$, $[\text{I}^-]=2{,}0\cdot 10^{-3}\,\text{mol}\cdot \text{L}^{-1}$.
> 2. **Ionenprodukt $Q$:**
>    $$Q=[\text{Pb}^{2+}]\cdot [\text{I}^-]^2=(1{,}0\cdot 10^{-3})\cdot (2{,}0\cdot 10^{-3})^2=4{,}0\cdot 10^{-9}\,\text{mol}^3\cdot \text{L}^{-3}$$
> 3. **Vergleich:** $Q=4{,}0\cdot 10^{-9}<K_L=1{,}4\cdot 10^{-8}$. Es fällt **kein** Niederschlag aus.

> [!question] Aufgabe 9 (Mittel — Konzentrationskette)
> Eine Kupfer-Konzentrationskette besteht aus zwei $\text{Cu}^{2+}/\text{Cu}$-Halbzellen mit $c_1=1{,}0\,\text{mol}\cdot \text{L}^{-1}$ und $c_2=0{,}010\,\text{mol}\cdot \text{L}^{-1}$ ($25\,^\circ\text{C}$). Welche Halbzelle ist die Anode und wie gross ist die Zellspannung $\Delta E$?

> [!success]- Lösung anzeigen
> - Die **verdünntere** Halbzelle ($c_2=0{,}010\,\text{mol}\cdot \text{L}^{-1}$) ist die **Anode** (Oxidation von $\text{Cu}$ zu $\text{Cu}^{2+}$).
> - Mit $z=2$ gilt:
>   $$\Delta E=\frac{0{,}059\,\text{V}}{2}\cdot \lg\left(\frac{1{,}0}{0{,}010}\right)=0{,}0295\,\text{V}\cdot 2=\mathbf{0{,}059\,\text{V}}$$

> [!question] Aufgabe 10 (Prüfungsniveau — $S_N1$ vs. $S_N2$)
> Vergleiche die Reaktion von $(R)\text{-2-Brombutan}$ mit:
> a) $\text{NaOH}$ in DMSO (polar-aprotisch)
> b) $\text{H}_2\text{O}$ (polar-protisch)
> Welcher Mechanismus dominiert jeweils? Wie lautet die Stereochemie des Produkts?

> [!success]- Lösung anzeigen
> 2-Brombutan ist ein **sekundäres** Halogenalkan; Nucleophil und Lösungsmittel geben den Ausschlag:
> a) **$\text{NaOH}$ in DMSO:** Starkes Nucleophil ($\text{OH}^-$) + polar-aprotisches Lösungsmittel $\rightarrow$ **$S_N2$** dominiert. Es erfolgt eine vollständige **Walden-Inversion**: Produkt ist **$(S)$-Butan-2-ol**.
> b) **$\text{H}_2\text{O}$:** Schwaches Nucleophil + polar-protisches Lösungsmittel (stabilisiert Carbokation) $\rightarrow$ **$S_N1$** dominiert. Das planare Carbokation wird von beiden Seiten angegriffen $\rightarrow$ **Racemat** aus $(R)$- und $(S)$-Butan-2-ol.

> [!question] Aufgabe 11 (Prüfungsniveau — Fischer-Veresterung vs. Verseifung)
> Du möchtest **Ethylethanoat** einmal im Labor herstellen und einmal vollständig wieder spalten.
> a) Warum reicht bei der Fischer-Veresterung ein Katalysator, während bei der alkalischen Verseifung eine **stöchiometrische** Menge $\text{NaOH}$ benötigt wird?
> b) Nenne zwei Massnahmen, um die Ausbeute der Fischer-Veresterung zu steigern.

> [!success]- Lösung anzeigen
> a) Bei der **Fischer-Veresterung** wird das Proton $\text{H}^+$ im letzten Schritt unverändert zurückgebildet (echter Katalysator). Bei der **alkalischen Verseifung** wird das $\text{OH}^-$-Ion **verbraucht**, weil die entstehende Essigsäure sofort zum Carboxylat-Anion ($\text{CH}_3\text{COO}^-$) deprotoniert wird ($\text{CH}_3\text{COOCH}_2\text{CH}_3+\text{NaOH}\to \text{CH}_3\text{COONa}+\text{CH}_3\text{CH}_2\text{OH}$). Genau dieser irreversible Schritt zieht das Gleichgewicht vollständig auf die Produktseite.
> b) Nach Le Chatelier: (1) Ein Edukt (z. B. Ethanol oder Essigsäure) im **Überschuss** einsetzen; (2) das entstehende **Wasser** kontinuierlich entfernen (z. B. mit einem Wasserabscheider oder Molekularsieb).

> [!question] Aufgabe 12 (Prüfungsniveau — Pufferherstellung & Basezugabe)
> Ein Ammonium-Puffer ($\text{p}K_s(\text{NH}_4^+)=9{,}25$) soll einen pH-Wert von $9{,}00$ haben.
> a) Berechne das benötigte Stoffmengenverhältnis $n(\text{NH}_3)/n(\text{NH}_4^+)$.
> b) Zu $500\,\text{mL}$ dieses Puffers mit $c(\text{NH}_4^+)=0{,}40\,\text{mol}\cdot \text{L}^{-1}$ werden $0{,}040\,\text{mol}$ festes $\text{NaOH}$ gegeben. Wie hoch ist der neue pH-Wert? (Volumenänderung vernachlässigbar.)

> [!success]- Lösung anzeigen
> a) Henderson-Hasselbalch:
>    $$9{,}00=9{,}25+\lg\left(\frac{n(\text{NH}_3)}{n(\text{NH}_4^+)}\right)\implies \frac{n(\text{NH}_3)}{n(\text{NH}_4^+)}=10^{-0{,}25}=\mathbf{0{,}562}$$
> b) Anfangsstoffmengen in $0{,}500\,\text{L}$:
>    - $n_0(\text{NH}_4^+)=0{,}40\cdot 0{,}500=0{,}200\,\text{mol}$
>    - $n_0(\text{NH}_3)=0{,}562\cdot 0{,}200=0{,}112\,\text{mol}$
>    Reaktion mit $0{,}040\,\text{mol}$ $\text{OH}^-$ ($\text{NH}_4^++\text{OH}^-\to \text{NH}_3+\text{H}_2\text{O}$):
>    - $n_{\text{neu}}(\text{NH}_4^+)=0{,}200-0{,}040=0{,}160\,\text{mol}$
>    - $n_{\text{neu}}(\text{NH}_3)=0{,}112+0{,}040=0{,}152\,\text{mol}$
>    Neuer pH:
>    $$\text{pH}=9{,}25+\lg\left(\frac{0{,}152}{0{,}160}\right)=9{,}25-0{,}022=\mathbf{9{,}23}$$

> [!question] Aufgabe 13 (Prüfungsniveau — Titrationskurve auswerten)
> $25{,}0\,\text{mL}$ einer schwachen Säure $\text{HA}$ ($\text{p}K_s=4{,}20$) werden mit $0{,}100\,\text{mol}\cdot \text{L}^{-1}$ $\text{NaOH}$ titriert. Der Äquivalenzpunkt liegt bei $V(\text{NaOH})=20{,}0\,\text{mL}$.
> a) Berechne die Ausgangskonzentration $c_0(\text{HA})$.
> b) Wie gross ist der pH-Wert bei $V(\text{NaOH})=10{,}0\,\text{mL}$?
> c) Berechne den pH-Wert am Äquivalenzpunkt ($V_{\text{NaOH}}=20{,}0\,\text{mL}$).

> [!success]- Lösung anzeigen
> a) Am ÄP gilt $n(\text{HA})=n(\text{NaOH})$:
>    $$c_0(\text{HA})=\frac{0{,}100\,\text{mol}\cdot \text{L}^{-1}\cdot 0{,}0200\,\text{L}}{0{,}0250\,\text{L}}=\mathbf{0{,}0800\,\text{mol}\cdot \text{L}^{-1}}$$
> b) Bei $V=10{,}0\,\text{mL}$ ist der **Halbäquivalenzpunkt** erreicht $\rightarrow$ **$\text{pH}=\text{p}K_s=4{,}20$**.
> c) Am ÄP liegen $n(\text{A}^-)=0{,}00200\,\text{mol}$ in $V_{\text{ges}}=45{,}0\,\text{mL}=0{,}0450\,\text{L}$ vor:
>    $$c(\text{A}^-)=\frac{0{,}00200}{0{,}0450}=0{,}0444\,\text{mol}\cdot \text{L}^{-1}$$
>    Mit $\text{p}K_b=14-4{,}20=9{,}80$:
>    $$\text{pOH}=\frac{1}{2}(9{,}80-\lg 0{,}0444)=\frac{1}{2}(9{,}80+1{,}35)=5{,}58\implies \text{pH}=14-5{,}58=\mathbf{8{,}42}$$

> [!question] Aufgabe 14 (Prüfungsniveau — pH-Abhängigkeit des Redoxpotentials)
> Berechne das Redoxpotential $E$ der Permanganat-Halbzelle ($\text{MnO}_4^-+8\,\text{H}^++5\,\text{e}^-\rightleftharpoons \text{Mn}^{2+}+4\,\text{H}_2\text{O}$, $E^\circ=+1{,}51\,\text{V}$) bei $25\,^\circ\text{C}$, $[\text{MnO}_4^-]=0{,}10\,\text{mol}\cdot \text{L}^{-1}$, $[\text{Mn}^{2+}]=0{,}010\,\text{mol}\cdot \text{L}^{-1}$ und **$\text{pH}=5{,}0$**. Kann Permanganat unter diesen Bedingungen Chloridionen ($E^\circ(\text{Cl}_2/\text{Cl}^-)=+1{,}36\,\text{V}$, Standardbedingungen) oxidieren?

> [!success]- Lösung anzeigen
> $$E=E^\circ+\frac{0{,}059\,\text{V}}{5}\cdot \lg\left(\frac{[\text{MnO}_4^-]\cdot [\text{H}^+]^8}{[\text{Mn}^{2+}]}\right)$$
> Mit $[\text{H}^+]=10^{-5}\,\text{mol}\cdot \text{L}^{-1}$ ergibt sich:
> $$\frac{[\text{MnO}_4^-]\cdot [\text{H}^+]^8}{[\text{Mn}^{2+}]}=\frac{0{,}10\cdot 10^{-40}}{0{,}010}=10^{-39}$$
> $$E=1{,}51\,\text{V}+0{,}0118\,\text{V}\cdot (-39)=1{,}51\,\text{V}-0{,}460\,\text{V}=\mathbf{+1{,}05\,\text{V}}$$
> Da $E(\text{MnO}_4^-/\text{Mn}^{2+})=+1{,}05\,\text{V}<E^\circ(\text{Cl}_2/\text{Cl}^-)=+1{,}36\,\text{V}$, kann Permanganat bei $\text{pH}=5{,}0$ **keine** Chloridionen oxidieren!

---

## Active Recall (Selbsttest)

#flashcards

**Welche funktionelle Gruppe hat die höchste IUPAC-Priorität?** :: Carbonsäure ($-\text{COOH}$, Suffix *-säure*).
**Wie benennt man einen Ester?** :: Alkoholteil als *-yl*, Säureteil als *-oat* (z. B. *Ethylethanoat*).
**Wann hat ein Alken die Konfiguration $Z$?** :: Wenn beide Gruppen mit CIP-Priorität 1 auf derselben Seite stehen (*zusammen*).
**Wohin muss CIP-Priorität 4 bei der $R/S$-Bestimmung zeigen?** :: Nach hinten; $1\to 2\to 3$ im Uhrzeigersinn = $R$, sonst $S$.
**Welche drei Phasen hat die radikalische Substitution ($S_R$)?** :: Kettenstart, Kettenfortpflanzung, Kettenabbruch.
**Wie lautet die Stabilitätsreihe für Radikale und Carbokationen?** :: $3^\circ>2^\circ>1^\circ>\text{Methyl}$.
**Was besagt die Markovnikov-Regel?** :: Bei $\text{H–X}$-Addition an ein unsymmetrisches Alken bindet H an das H-reichere C-Atom (stabileres Carbokation).
**Wie lautet das Geschwindigkeitsgesetz von $S_N2$?** :: $v=k[\text{R–X}][\text{Nu}^-]$ (2. Ordnung).
**Welche Stereochemie zeigen $S_N2$ und $S_N1$?** :: $S_N2$: Walden-Inversion; $S_N1$: Racemisierung.
**Welches Lösungsmittel begünstigt $S_N1$ bzw. $S_N2$?** :: $S_N1$: polar-protisch ($\text{H}_2\text{O}$); $S_N2$: polar-aprotisch (DMSO, Aceton).
**Warum ist die alkalische Verseifung irreversibel?** :: Die Carbonsäure wird sofort irreversibel zum Carboxylat ($\text{R–COO}^-$) deprotoniert.
**Wie hängen $K_L$ und $s$ beim Typ $\text{AB}_2$ zusammen?** :: $K_L=4s^3$, also $s=\sqrt[3]{K_L/4}$.
**Wann fällt ein Niederschlag aus?** :: Wenn das Ionenprodukt $Q>K_L$ ist.
**Wie wirkt ein gleichioniger Zusatz auf die Löslichkeit?** :: Er senkt die Löslichkeit (Le Chatelier).
**Wie lautet die Henderson-Hasselbalch-Gleichung?** :: $\text{pH}=\text{p}K_s+\lg([\text{A}^-]/[\text{HA}])$.
**Wo liegt der optimale Pufferbereich?** :: Bei $\text{pH}=\text{p}K_s\pm1$; Maximum am Halbäquivalenzpunkt ($\text{pH}=\text{p}K_s$).
**Wo liegt der ÄP bei schwacher Säure + starker Base?** :: Im basischen Bereich ($\text{pH}>7$), wegen $\text{A}^-$.
**Wie lautet die Faraday-Formel für die Masse $m$?** :: $m=(M\cdot I\cdot t)/(z\cdot F)$ ($F=96\,485\,\text{C}\cdot \text{mol}^{-1}$).
**Welche Halbzelle ist in einer Konzentrationskette die Anode?** :: Die verdünntere Halbzelle (Oxidation).
**Wie hängt $E(\text{H}^+/\text{H}_2)$ vom pH-Wert ab ($25\,^\circ\text{C}$)?** :: $E=-0{,}059\,\text{V}\cdot \text{pH}$.
