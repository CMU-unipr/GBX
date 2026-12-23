// In-app guide. Every panel has a "?" button that opens one of these topics.
// Text is written for people who are new to genomics and RNA-seq.
// Mini-markup: paragraphs separated by blank lines, "- " for list items,
// **bold**, `code`, and [[topic-id|link text]] for links to other topics.

export interface HelpTopic {
  id: string;
  title: string;
  /** one-line answer shown first */
  summary: string;
  sections: { heading: string; body: string }[];
  group: 'Start' | 'Genome' | 'RNA-seq' | 'Statistics' | 'Tools';
}

import { refList, allReferences } from './references';

/** shown wherever GBX predicts something from the sequence */
const PREDICTION = `**Warning: these results are calculated by the program, nobody observed them in an experiment.**
- **How they are obtained.** GBX looks in the DNA sequence (and, when you loaded it, in the RNA-seq coverage) for the features that such elements usually have, for example a typical sequence, a hairpin, or a short distance between two genes.
- **Why they can be wrong.** A typical sequence can occur by chance where there is nothing, and a real element can look unusual. So some results in the list are false, and some real elements are missing from it. The rules also come mostly from *Escherichia coli* and fit distant bacteria less well.
- **How to use them.** As a guide to decide what to check, not as a result. Before you draw a conclusion, confirm the ones that matter with an experiment (for example a reporter fusion, 5′ RACE, dRNA-seq, a gel-shift assay or a mutant).
- **How to report them.** Write "predicted" or "putative" (for example "a predicted promoter"), and cite the method.`;

export const TOPICS: HelpTopic[] = [
  {
    id: 'getting-started',
    group: 'Start',
    title: 'Getting started',
    summary: 'Open a genome, explore it, then add RNA-seq data to measure and compare gene expression.',
    sections: [
      {
        heading: 'The usual path',
        body: `1. **Open a genome**: a GenBank (.gb, .gbk, .gbff), EMBL, GFF3 or FASTA file. Multi-record files with many contigs are fully supported. See [[genome-files]].
2. **Explore**: search a gene, zoom into a locus, read the sequence and the six reading frames. See [[locus-view]].
3. **Add RNA-seq data**: in the **Samples** tab add your BAM files (with their .bai index) and give each one a condition, for example "control" and "heat". See [[rnaseq-basics]].
4. **Look at expression**: the **Expression** tab lists reads per gene, normalised as CPM, TPM or RPKM. See [[normalization]].
5. **Compare conditions**: the **Differential expression** tab tests which genes change, with plots that show the result at a glance. See [[differential-expression]].
6. **Look beyond the annotation**: the **Unannotated transcripts** tab lists RNA made from regions without a gene (small RNAs, antisense RNAs, UTRs). See [[unannotated]].
7. **Check your samples**: the **Sample QC** tab tells you whether the libraries look healthy and whether replicates agree. See [[qc]] and [[pca]].
8. **Save figures** for slides and papers ([[figures]]) and **save a project** (Ctrl+S) to reopen everything later.`,
      },
      {
        heading: 'No data yet?',
        body: `Use **Try the example data** on the start screen. It opens a small synthetic bacterial genome with three "control" and three "heat" RNA-seq samples, so every function can be tried and learned without your own files.`,
      },
      {
        heading: 'Moving around',
        body: `- Drag the view to move, use the mouse wheel to zoom; double-click centres the view on a gene or a point without changing the zoom.
- Drag on the ruler to zoom into a region; Shift + drag to select a region and work with its sequence.
- Keyboard: \`/\` search, \`←\` \`→\` move, \`+\` \`−\` zoom, \`0\` whole sequence, \`[\` \`]\` previous/next gene, \`PageUp\` \`PageDown\` previous/next contig, \`Esc\` clear the selection.`,
      },
      {
        heading: 'New versions',
        body: `A few seconds after starting, GBX asks GitHub whether a newer version has been published (at most once a day, and only the version number: nothing about your files is sent). If there is one, a green **New version … : download** button appears at the bottom right.
- **Download** gets the installer (on Windows directly; on macOS and Linux the release page opens, where you pick the file for your system). Install it over the old version: settings, recent files and projects are kept.
- **What's new** opens the list of changes.
- **×** hides the notice until an even newer version comes out.
- You can check by hand in **Settings → Updates → Check now**, or type "update" in the command palette (Ctrl/⌘+K), and turn the automatic check off there.`,
      },
      {
        heading: 'Making space on a small screen',
        body: `- **Panels ▾** (top bar) shows or hides the sidebar, the sequence, the tables and the details, and offers three quick layouts: **Genome first** (sidebar hidden, tables reduced to their tabs: the genome and all the RNA-seq tracks get the space), **Balanced** and **Tables first** (large tables and plots for the analyses). **Focus** keeps only the genome view.
- The **▁** button at the right of the table tabs reduces the tables to their row of tabs; click any tab to open them again. **⤢** enlarges them to the whole height.
- When some tracks do not fit, a **▼ tracks below** button appears at the bottom of the genome view: click it or scroll inside the view (the ruler stays at the top). **One track per condition** draws the mean of the replicates instead of one track per sample.
- In the details panel, click a section title (Qualifiers, Protein, DNA sequence) to fold it; GBX remembers your choice.
- On a window less than about 950 points tall the sequence becomes the first tab of the tables instead of a separate strip.
- **Colours ▾** (above the view) explains the colour of each feature type and lets you hide the types you do not need; on very wide screens the colours are also shown directly in the header.
- On a short panel the differential-expression summary folds its explanations behind **details**, so the gene table keeps its rows.
- **Guided tour**: a one-minute tour of the main areas appears after the first genome you open; restart it from this page or by typing *tour* in the analysis finder (Ctrl/⌘+K).`,
      },
      {
        heading: 'The search box',
        body: `One box for everything: a gene name, a locus tag or a word of the product (*kinase*, *ribosomal*) lists the matching features in all contigs; a position (*35000*, *1000-2000*, *contig:1,000-2,000*) goes there with Enter; a **DNA sequence** of at least 8 bases (for example a primer) is searched on both strands, exactly, or with one mismatch when it has 15 or more bases and no exact match. Click a result, or press Enter for the first one. **Back** (‹) and **Forward** (›) move through the places you visited, like in a web browser.`,
      },
    ],
  },
  {
    id: 'genome-files',
    group: 'Genome',
    title: 'Genome files and records',
    summary: 'A genome file holds one or more records (sequences), each with its annotated features.',
    sections: [
      {
        heading: 'What it is',
        body: `A **record** is one continuous DNA sequence: a chromosome, a plasmid or a contig of a draft assembly. A **multi-record** file (common when you download an assembly from NCBI) contains many of them one after the other. GBX reads them all and lists them in the **Contigs** tab.

Formats:
- **GenBank** and **EMBL**: sequence plus annotation (genes, CDS, RNAs...) in one file.
- **GFF3**: annotation only, optionally followed by the sequence after a \`##FASTA\` line.
- **FASTA**: sequence only, no annotation.
Files compressed with gzip (.gz) are opened directly.`,
      },
      {
        heading: 'Warnings',
        body: `If something in the file cannot be read (for example an unusual location), GBX skips that item and reports it in **warnings** at the bottom of the window. The rest of the file is still usable.`,
      },
    ],
  },
  {
    id: 'contigs',
    group: 'Genome',
    title: 'Contigs and the contig table',
    summary: 'Each contig is a separate sequence; the table compares their size, GC content, genes and RNA-seq coverage.',
    sections: [
      {
        heading: 'What it is',
        body: `A **contig** is a stretch of sequence assembled from sequencing reads. A finished bacterial genome usually has one circular chromosome and possibly plasmids; a draft assembly has many linear contigs.

The **Contigs** tab on the left lists them with their length; click one to show it. The **Contigs** table at the bottom adds GC content, number of genes and, when samples are loaded, the mean read depth of each sample on each contig.`,
      },
      {
        heading: 'How to read the table',
        body: `- **GC %**: fraction of G and C bases. A contig with a GC content very different from the chromosome may come from a plasmid, a phage or a contaminant.
- **Genes / CDS / RNA**: annotated features on the contig.
- **Mean depth**: average number of reads covering each base. In RNA-seq it reflects how much the contig is transcribed; comparing a plasmid with the chromosome shows whether plasmid genes are, on average, more or less expressed.`,
      },
      {
        heading: 'Searching across contigs',
        body: `The search box at the top always searches **all contigs** at once. Results show the contig name next to each hit; choosing a result jumps to that contig.`,
      },
    ],
  },
  {
    id: 'features',
    group: 'Genome',
    title: 'The gene list, locus tags and FASTA export',
    summary: 'The Genes tab under the view lists one gene per row with its locus tag and product (its function). Select one or several genes to see or save their DNA or protein sequences.',
    sections: [
      {
        heading: 'What the gene list is',
        body: `The **Genes** tab, right under the genome view, lists the annotated genes one per row, like the list under the sequence in Artemis: **locus tag**, gene name (when known), **product** (the function written in the annotation), start, end, strand (+ or −) and length.
- With **Follow the view** on (the default), the list scrolls by itself to the genes you are looking at, which are marked by a coloured bar on the left.
- **Click** a row to centre the genome on that gene and open its details (with the DNA and protein sequence).
- Type in **Filter** to find a gene by locus tag, name or product (for example "ribosomal" or "hypothetical").
- Click a column header to sort; click again to reverse.
- With several contigs, the list shows the contig in view; choose **All contigs** to list everything.`,
      },
      {
        heading: 'Selecting several genes',
        body: `- **Tick the box** at the start of a row to select the gene (the box in the header selects or deselects all listed genes). A plain click on a row only shows the gene: the ticks stay.
- **Ctrl-click** (**⌘-click** on Mac) on a row adds or removes it; **Shift-click** selects every row between the last one and this one.
- **Ctrl+A** (**⌘A**) selects all listed genes: filter first (for example "transporter") to select a whole group. **Esc** clears the selection.
- In the genome view, **Ctrl/⌘-click** on gene arrows adds them too. Selected genes are **framed in amber** in the view, so you can see them among their neighbours.
- The bar above the list shows how many genes are selected: **◀ ▶** visit them one by one along the genome (the view jumps to each, to study its neighbourhood), **Only selected** lists just them.`,
      },
      {
        heading: 'Selecting genes from a list of locus tags',
        body: `Click **Select from a list…** above the gene list and paste the locus tags (or gene names) you are interested in, one per line or separated by spaces or commas — for example a column copied from Excel — or open a text/CSV file (only its first column is read). GBX ticks those genes, lists only them and shows the first; it tells you which names were not found (a typo, a different annotation version or another genome), and you can copy that list.
Tick **Add to the genes already selected** to combine several lists.`,
      },
      {
        heading: 'A table of the selected genes (Excel)',
        body: `**Table (Excel)** in the selection bar (or right-click → Save table) saves an Excel file with one row per gene: locus tag, gene name, product, contig, start, end, strand, length in nucleotides and amino acids, pseudogene, old locus tag, protein ID, EC number, database cross-references, note, location, and the **DNA and protein sequences**. The sheet has filters on every column. Right-click the button for a CSV file instead.`,
      },
      {
        heading: 'Primers and similar genes for the selection',
        body: `- **qPCR primers** designs the best primer pair inside each selected gene, checked on the whole genome, and lets you copy them as name + sequence for an oligo order or save them as Excel.
- **Find similar** looks for similar proteins in this genome and in the other open genomes (see "Similar sequences").`,
      },
      {
        heading: 'Saving sequences (FASTA)',
        body: `**Right-click** a gene (in the list or in the view) for a menu — it acts on the selected genes when you right-click one of them, otherwise only on the gene clicked: save or copy the **nucleotide** FASTA (the DNA of the gene, in the gene's direction, joins included) or the **protein** FASTA (the annotated translation, or GBX's own translation when the file has none). With several genes selected you get one **multi-FASTA** file with all of them; the bar above the list has the same buttons.
- Each header reads \`>locus_tag gene product [contig:start-end(strand)]\`, so the file opens directly in BLAST, MEGA, Jalview or a text editor.
- Protein FASTA contains only protein-coding genes (CDS); rRNA, tRNA and other features are skipped and GBX tells you how many.
- Files with annotation but no DNA sequence (some GFF files) cannot give sequences.`,
      },
      {
        heading: 'Common feature types',
        body: `- **gene**: the region of a gene.
- **CDS** (coding sequence): the part translated into protein, from the start codon to the stop codon.
- **rRNA**, **tRNA**, **ncRNA**: RNA genes that are not translated.
- **pseudogene** (drawn with stripes): a gene that lost its function, for example because of a frameshift or an early stop codon.
- **misc_feature**, **repeat_region**, **mobile_element**, **regulatory**: other annotated elements.`,
      },
      {
        heading: 'Qualifiers',
        body: `Each feature has qualifiers such as:
- **locus_tag**: a unique identifier of the gene in this genome (for example \`LBL_RS16960\`). It is the most reliable way to name a gene.
- **gene**: the short gene name, when known (for example \`dnaA\`).
- **product**: what the gene makes (for example "chromosome partitioning protein ParA").
- **protein_id**, **db_xref**: links to databases.
- **translation**: the protein sequence.
In **Settings → Gene labels** you choose whether arrows show the locus tag, the gene name or the product.`,
      },
      {
        heading: 'Why genes appear twice in the file',
        body: `NCBI files usually contain a **gene** feature and a **CDS** (or RNA) feature for the same gene. GBX hides the gene copy by default so each gene is drawn once; turn this off in Settings if you want to see both.`,
      },
    ],
  },
  {
    id: 'locus-view',
    group: 'Genome',
    title: 'Reading the locus view',
    summary: 'From top to bottom: ruler, GC content, genes on the forward strand, reading frames, DNA, reverse frames, genes on the reverse strand, RNA-seq tracks.',
    sections: [
      {
        heading: 'What you see',
        body: `- **Ruler**: positions on the sequence (1-based, as in GenBank).
- **GC plot**: GC content along the view; the dashed line is the average of the whole sequence.
- **Genes above the DNA** are on the **forward (+) strand** and are read left to right; **genes below** are on the **reverse (−) strand** and are read right to left. The arrow head points to the end of the gene (3′ end).
- **Reading frames** +1, +2, +3 and −1, −2, −3 show stop codons as dark ticks; each CDS is also drawn as a band on the frame it uses. See [[reading-frames]].
- **DNA**: the two strands, written as letters when you zoom in enough.
- **RNA-seq tracks** (when samples are loaded): coverage of each sample. See [[coverage]].`,
      },
      {
        heading: 'Choosing what is shown',
        body: `The **Tracks** menu above the view turns each element on or off: GC content, GC skew, GC frame plot, reading frames, bases, the sequence pane, gene labels (locus tag, gene name or product), and each RNA-seq sample, one by one or by condition. Hiding what you do not need leaves more room for the rest. Genes sit next to the DNA; other features (regulatory regions, repeats, mobile elements) are drawn in rows further out.`,
      },
      {
        heading: 'The strip at the top: the whole sequence',
        body: `The thin strip above the view is a map of the **whole contig or chromosome**, from its first to its last base.
- The **box** is the part shown in the view below. Drag it to move along the genome, or click anywhere to jump there.
- Marks **above** the line are genes on the + strand, marks **below** genes on the − strand.
- On a short contig **each block is one gene**, in the colour of its type. On a chromosome there are too many to draw one by one, so the strip becomes a histogram: **the taller the bar, the more genes** in that stretch. Gaps are stretches with few annotated genes; a long run of bars on one side only means that the genes there all point the same way.`,
      },
      {
        heading: 'Two zoom levels together: genes above, letters below',
        body: `Below the genome view, the **sequence pane** shows the bases and the six-frame translation of a short window, like the lower panel of Artemis. The dashed box in the genome view marks what it magnifies, and **the two move together**: moving the genome view carries the sequence along, and sliding the sequence past the edge carries the genome view along.
- Click a gene to go to its start codon, or an empty point to go to that base; drag or scroll inside the pane to slide.
- In a low window (small laptops) the pane becomes the **Sequence** tab of the tables; click **Keep under the genome** there to have both levels always visible.`,
      },
      {
        heading: 'Colours',
        body: `Colours mark the feature type; the legend is at the top right of the view. Striped features are pseudogenes. A thick outline marks the selected feature.`,
      },
    ],
  },
  {
    id: 'reading-frames',
    group: 'Genome',
    title: 'Reading frames, stop codons and ORFs',
    summary: 'DNA can be read in three ways on each strand; long stretches without stop codons (ORFs) are where genes are.',
    sections: [
      {
        heading: 'What it is',
        body: `Proteins are encoded by **codons**, groups of three bases. Depending on where you start, each strand can be read in three **frames**, so there are six frames in total: +1, +2, +3 on the forward strand and −1, −2, −3 on the reverse strand.

Three codons (TAA, TAG, TGA in the bacterial code) are **stop codons**: translation ends there. In random DNA a stop codon appears about every 20 codons, so a long region without stops in one frame — an **open reading frame (ORF)** — usually means a real gene.`,
      },
      {
        heading: 'How to read it',
        body: `- Dark ticks are stop codons, green ticks are ATG start codons.
- Each annotated CDS is shaded on its frame: you should see a long gap between stops exactly under it.
- A CDS that jumps from one frame row to another contains a **frameshift** (for example the prfB gene, which uses a programmed +1 frameshift).
- Zoom in to read the amino acids: those inside a CDS are in bold, stops are red boxes, methionines (M) are green.`,
      },
      {
        heading: 'Genetic code',
        body: `Bacteria, archaea and plastids use code 11; Mycoplasma uses code 4, where TGA is not a stop. Change it in Settings if your organism uses another code.`,
      },
    ],
  },
  {
    id: 'gc-content',
    group: 'Genome',
    title: 'GC content, GC skew and GC frame plot',
    summary: 'Three plots of base composition, shown or hidden from the Tracks menu above the view.',
    sections: [
      {
        heading: 'GC content',
        body: `The purple line is the GC fraction in a sliding window (its size, about 1/40 of the view, is written on the plot); the dashed line is the average of the whole sequence and the shaded area the difference from it. Regions clearly below or above the average for several kilobases are often **genomic islands**, prophages or plasmid-derived DNA, which came from organisms with a different GC content.`,
      },
      {
        heading: 'GC skew',
        body: `(G − C) / (G + C) in the same windows: green above zero (more G), pink below (more C). In most bacteria the leading strand of replication is rich in G, so the skew changes sign at the **origin** and at the **terminus** of replication. Zoom out to the whole chromosome to see it.`,
      },
      {
        heading: 'GC frame plot',
        body: `As in Artemis: the GC content of the **third position of codons** in each of the three forward reading frames (+1 red, +2 green, +3 blue), in a sliding window of at least 120 bp. In genomes with a high GC content (above about 55%), the third codon position of real genes is very GC-rich, so the frame of a gene on the + strand shows the highest line along the gene. It helps to check start codons and frameshifts and to spot genes missing from the annotation. Shown below 250 kb.`,
      },
    ],
  },
  {
    id: 'region',
    group: 'Genome',
    title: 'Selecting a region',
    summary: 'Hold Shift and drag in the view to select any stretch of DNA, then copy or translate it.',
    sections: [
      {
        heading: 'What you can do',
        body: `The side panel shows the length and GC content of the selection and lets you copy the sequence, its reverse complement (the other strand read 5′→3′) or its translation in any of the six frames. Use it to check a promoter, an intergenic region or a short ORF.`,
      },
    ],
  },
  {
    id: 'rnaseq-basics',
    group: 'RNA-seq',
    title: 'RNA-seq in a nutshell',
    summary: 'RNA is converted to DNA, sequenced as short reads and aligned to the genome; more reads on a gene means more RNA from that gene.',
    sections: [
      {
        heading: 'From cells to BAM files',
        body: `1. RNA is extracted from the cells, often after removing ribosomal RNA (rRNA), which is otherwise the vast majority.
2. It is converted to DNA and sequenced as millions of short **reads**.
3. An aligner (for example Bowtie2, BWA or STAR) finds where each read comes from in the genome and writes a **BAM** file.
4. The BAM is sorted by position and indexed (\`samtools index\`), which creates the **.bai** file GBX needs to jump quickly to any region.`,
      },
      {
        heading: 'What GBX does with it',
        body: `- Draws the **coverage** (how many reads cover each base) and, zoomed in, the reads themselves.
- Counts reads per gene exactly as featureCounts does (see [[counting]]).
- Normalises counts so samples and genes can be compared (see [[normalization]]).
- Tests differences between conditions (see [[differential-expression]]).`,
      },
      {
        heading: 'Matching BAM and genome',
        body: `The sequence names in the BAM must correspond to the records of the genome (for example \`NZ_CP009072.1\`). GBX matches them by name, accession or version, and as a last resort by length; names that do not match are reported.`,
      },
    ],
  },
  {
    id: 'samples',
    group: 'RNA-seq',
    title: 'Samples, conditions and replicates',
    summary: 'Each BAM is a sample; samples grown in the same way form a condition; samples of one condition are replicates.',
    sections: [
      {
        heading: 'Setting them up',
        body: `Add BAM files in the **Samples** tab (or drag them into the window). GBX guesses the condition from the file name — \`heat_1\`, \`heat_2\` → "heat" — and you can change it. Name and condition are saved in the project.`,
      },
      {
        heading: 'Replicates matter',
        body: `**Biological replicates** are independent cultures grown in the same condition. They tell you how much expression varies by chance, which is what a statistical test needs. See [[replicates]].`,
      },
    ],
  },
  {
    id: 'replicates',
    group: 'Statistics',
    title: 'One replicate or three?',
    summary: 'With one sample per condition you can only see fold changes; with replicates you can tell real changes from noise.',
    sections: [
      {
        heading: 'Why',
        body: `Two cultures grown in the same way never give exactly the same counts. Without replicates there is no way to know whether a two-fold difference is a real effect or ordinary variation, so no p-value can be computed honestly.`,
      },
      {
        heading: 'What GBX does',
        body: `- **1 sample per condition**: fold changes only, shown as exploratory. Treat them as hypotheses and confirm interesting genes by qPCR (GBX can design the primers).
- **2 samples in a condition**: a test is possible but weak.
- **3 or more per condition**: the recommended minimum; the test can estimate the variability of each gene.`,
      },
    ],
  },
  {
    id: 'library-types',
    group: 'RNA-seq',
    title: 'Library type: stranded or not',
    summary: 'A stranded library remembers which DNA strand the RNA came from; GBX detects the type automatically.',
    sections: [
      {
        heading: 'The three types',
        body: `- **Stranded reverse** (dUTP, Illumina TruSeq Stranded, most common): read 1 lies on the strand **opposite** to the gene.
- **Stranded forward** (for example some ligation kits): read 1 lies on the **same** strand as the gene.
- **Unstranded**: reads come from both strands at random; you cannot tell sense from antisense RNA.`,
      },
      {
        heading: 'Why it matters',
        body: `With a stranded library GBX counts only reads in the right orientation, separates overlapping genes on opposite strands, and can measure **antisense** transcription (see [[antisense]]). Using the wrong type gives almost empty counts (or counts that belong to the other strand).`,
      },
      {
        heading: 'Automatic detection',
        body: `GBX looks at reads that fall on a single gene: if more than 75% are on the gene's strand the library is "forward", if fewer than 25% it is "reverse", otherwise "unstranded". The detected type is shown for each sample; you can override it in the Samples tab.`,
      },
    ],
  },
  {
    id: 'coverage',
    group: 'RNA-seq',
    title: 'Reading the coverage tracks',
    summary: 'The height of each track is how many reads cover each position; for stranded data, + strand RNA goes up and − strand RNA goes down.',
    sections: [
      {
        heading: 'How to read it',
        body: `- One track per sample, coloured by condition.
- **Stranded libraries**: the part above the line is RNA from the **+ strand** (genes drawn above the DNA), the paler part below the line is RNA from the **− strand**.
- **Unstranded**: one area, both strands together.
- All tracks share **the same scale**, written at the top right, so heights can be compared between samples.`,
      },
      {
        heading: 'Folding the tracks',
        body: `The coverage tracks start under a header row, **RNA-seq coverage · N samples**. Click it to fold all the tracks into that one row and give the space back to the genes; click it again (or use **Tracks → Show the coverage tracks**) to see them. When you load new BAM files the tracks unfold by themselves.`,
      },
      {
        heading: 'One track per condition',
        body: `With three replicates per condition the view can get crowded. **One track per condition** (Samples tab) draws the mean of the replicates of each condition instead, so control and treatment can be compared at a glance. Turn it off to check that the replicates agree.`,
      },
      {
        heading: 'Normalised depth',
        body: `With **normalised coverage** on (the default), depth is divided by the number of reads in the sample and multiplied by one million ("per million reads"). This makes a sample sequenced twice as deeply look the same as the others.`,
      },
      {
        heading: 'Scale and peaks',
        body: `rRNA genes are often thousands of times more covered than other genes. The linear scale is therefore cut near the 90th percentile of what is visible: peaks above it are flattened and marked with a dark cap. Use the **logarithmic scale** to see high and low expression together.`,
      },
    ],
  },
  {
    id: 'reads',
    group: 'RNA-seq',
    title: 'Reading individual reads',
    summary: 'Click "Reads" on a sample to see its reads when zoomed to 50 kb or less.',
    sections: [
      {
        heading: 'How to read it',
        body: `- Blue reads come from RNA of the **+ strand**, orange from the **− strand** (for unstranded data: the strand the read aligned to).
- Coloured ticks inside a read are **mismatches** to the genome (the colour is the base in the read). A mismatch at the same position in most reads suggests a real mutation (SNP) in your strain.
- A thin dark line is a **deletion**, a purple mark an **insertion**.
- Pale reads map to several places in the genome (multi-mapping) or have a low mapping quality; they are not counted.
- With very many reads, an even sample is drawn and the total is shown.`,
      },
    ],
  },
  {
    id: 'counting',
    group: 'RNA-seq',
    title: 'How reads are counted',
    summary: 'A read (or read pair) is counted for a gene when it overlaps that gene, and only that gene, by at least one base — exactly as featureCounts does.',
    sections: [
      {
        heading: 'The rules',
        body: `- A read must overlap the gene by at least 1 base, on the right strand for stranded libraries.
- A read overlapping **two genes** is **ambiguous** and not counted (common in operons where genes overlap).
- Reads that map to several places (**multi-mapping**, NH > 1), secondary and supplementary alignments are skipped.
- In paired-end data each **fragment** (read pair) counts once. If the two reads touch different genes, the gene touched by both wins.
- Counted features: CDS, rRNA, tRNA and other RNA genes, plus genes without a CDS/RNA child.
- Two features with the same **locus_tag** (two proteins from one gene, as for infB or dnaX of *E. coli*) are counted together as one gene.`,
      },
      {
        heading: 'Verified',
        body: `GBX was checked against featureCounts 2.0.6 for all three library types, on simulated data and on real published data of *E. coli* K-12 (12 single-end samples, GEO GSE255764, and paired-end samples, GSE192799; first 3 million reads or 1 million pairs of each): every count of every gene is identical. On the same 12 samples the statistics agree with DESeq2 1.42 in all six comparisons and in the likelihood-ratio test (fold changes within 0.002, 97% or more of the significant genes in common). The commands are in scripts/validation/real_data.sh.`,
      },
      {
        heading: 'Filters',
        body: `In the Samples tab you can require a minimum mapping quality (MAPQ) or include multi-mapping reads. Changing them re-reads the BAM files.`,
      },
      {
        heading: 'References',
        body: refList('liao2014'),
      },
    ],
  },
  {
    id: 'normalization',
    group: 'RNA-seq',
    title: 'Raw counts, CPM, RPKM and TPM',
    summary: 'Raw counts depend on sequencing depth and gene length; normalised values correct for one or both.',
    sections: [
      {
        heading: 'The units',
        body: `- **Raw counts**: reads assigned to the gene. Needed by statistical tools such as DESeq2 and edgeR. Not comparable between samples with different depth.
- **CPM** (counts per million) = count ÷ total counted reads × 1,000,000. Corrects for sequencing depth. Use it to compare **the same gene between samples**.
- **RPKM** (reads per kilobase per million; called FPKM for read pairs) = CPM ÷ gene length in kb. Corrects for depth and length.
- **TPM** (transcripts per million) = (count ÷ length) rescaled so that every sample sums to 1,000,000. Like RPKM but the totals are equal in every sample, so the share of each gene is directly comparable. Use TPM to compare **different genes within a sample**.
- **Normalised counts (DESeq2)** = count ÷ size factor of the sample (median of ratios). The values behind the test and its plots. Use them to compare **the same gene between samples**.
- **CPM with TMM (edgeR)** = CPM corrected with the trimmed mean of M-values. Like the previous one, it resists a few genes that take most of the reads.`,
      },
      {
        heading: 'A worked example',
        body: `A gene of 2,000 bp has 500 reads in a sample with 10 million counted reads.
- CPM = 500 ÷ 10,000,000 × 1,000,000 = **50**
- RPKM = 50 ÷ 2 kb = **25**
A gene of 1,000 bp with 250 reads has the same RPKM (25): per base of gene it is equally expressed, even though it has half the reads.`,
      },
      {
        heading: 'Pitfalls',
        body: `- None of these units is used for statistical testing; tests use raw counts with size factors (see [[differential-expression]]).
- If one gene takes a large share of the reads (rRNA, for example), CPM and TPM of all other genes go down. The size factors used by the test are robust to this.`,
      },
      {
        heading: 'References',
        body: refList('anders2010', 'robinson2010', 'mortazavi2008', 'wagner2012'),
      },
    ],
  },
  {
    id: 'qc',
    group: 'RNA-seq',
    title: 'Sample quality: what the numbers mean',
    summary: 'A healthy library has most reads assigned to genes, little rRNA (if depleted) and replicates that agree.',
    sections: [
      {
        heading: 'Metrics',
        body: `- **Reads (or pairs)**: how many passed the filters. GBX judges them as reads assigned per gene: 300 or more is plenty, below 50 counts get noisy. For a bacterium with 4,000 genes, a few million reads is plenty.
- **Assigned**: share counted on genes. Above 70% is good; much lower values suggest the wrong library type, the wrong genome, or many intergenic reads.
- **Ambiguous**: reads on two overlapping genes. A few percent is normal.
- **No gene**: reads outside annotated genes (intergenic RNA, unannotated genes, genomic DNA contamination).
- **rRNA**: share of assigned reads on rRNA genes. Total RNA without depletion is often 80–95% rRNA; after depletion 1–20% is typical. A high value leaves fewer reads for mRNA.
- **Multi-mapping**: reads that map to repeated regions (rRNA operons, transposons); they are not counted.
- **Strandedness**: share of reads on the same strand as the gene. About 50% means an unstranded library; above 90% (or below 10%, for reverse-stranded kits) means stranded. See [[library-types]].`,
      },
      {
        heading: 'Traffic lights',
        body: `GBX colours each value green (fine), amber (worth a look) or red (likely problem) using the ranges above. They are guidelines, not hard rules: what matters most is that samples you compare are similar to each other.`,
      },
      {
        heading: 'What to do with a red value',
        body: `- **Low assigned share** in all samples: check the library type (Samples tab) and that the BAM files were aligned to this genome (see [[reference-audit]]).
- **One sample unlike its replicates** (here or in the PCA): check its metrics, the lab notes and the sample labels before excluding it; never exclude a sample only because it weakens a result you hoped for.
- **High rRNA**: the depletion failed or was not done; the sample is usable if enough reads remain on genes, but it will be noisier.`,
      },
    ],
  },
  {
    id: 'pca',
    group: 'Statistics',
    title: 'PCA and sample correlation',
    summary: 'Both show whether replicates resemble each other more than they resemble the other condition.',
    sections: [
      {
        heading: 'PCA (principal component analysis)',
        body: `Each sample is a point; samples with similar expression across many genes are close together. PC1 (horizontal) is the direction along which the samples differ the most, PC2 the second; the percentages say how much of the total variation each axis explains.

**Good result**: replicates of a condition cluster together, conditions are separated, usually along PC1. **Warning signs**: a replicate far from its group (possible outlier or sample swap), or conditions mixed together (small effect, or a batch effect stronger than the condition).

GBX uses the 500 most variable genes, on log2 of normalised counts plus one.`,
      },
      {
        heading: 'Correlation heatmap',
        body: `Each cell is the Pearson correlation between two samples, computed on log2 normalised counts. Values close to 1 (dark) mean very similar profiles. Replicates typically correlate above 0.95; a sample with clearly lower values than its replicates deserves a check.`,
      },
      {
        heading: 'Pitfalls',
        body: `With 3 samples per condition a PCA is a rough picture: one odd sample can dominate PC1. Batch effects (samples processed on different days) can separate groups as strongly as the treatment; if the samples of each condition were processed together, the two cannot be told apart. The correlation of replicates is usually very high in bacteria (above 0.95), so small differences between 0.97 and 0.99 are not meaningful.`,
      },
    ],
  },
  {
    id: 'log2fc',
    group: 'Statistics',
    title: 'Fold change and log2 fold change',
    summary: 'The fold change is how many times higher a gene is in one condition; log2 makes up and down changes symmetric.',
    sections: [
      {
        heading: 'How to read it',
        body: `log2 fold change (log2FC) of condition B versus condition A:
- **0**: no change
- **1**: twice as high in B; **2**: four times; **3**: eight times
- **−1**: half in B; **−2**: a quarter
The fold change itself is 2^log2FC. GBX also writes it in words, for example "about 6.2× higher in heat".`,
      },
      {
        heading: 'Pitfalls',
        body: `Large fold changes on genes with very few reads are unreliable: going from 1 to 4 reads is "4×" but means little. Look at the mean expression and at the adjusted p-value, not only at the fold change.`,
      },
    ],
  },
  {
    id: 'differential-expression',
    group: 'Statistics',
    title: 'Differential expression',
    summary: 'For every gene, GBX estimates the fold change between two conditions and how likely such a change is to arise by chance.',
    sections: [
      {
        heading: 'What the test does',
        body: `GBX follows the method of **DESeq2**, the most used tool for this task:
1. **Size factors** make samples comparable despite different sequencing depth (median-of-ratios method).
2. For each gene it estimates how variable expression is between replicates (the **dispersion**), borrowing information from genes with similar expression so that estimates are stable with few replicates.
3. A **Wald test** compares the two condition means and gives a **p-value**.
4. P-values are corrected for testing thousands of genes at once (**Benjamini–Hochberg**), giving the **adjusted p-value (padj)**.
All the samples of the project take part, also those of the other conditions: more samples measure the variability of each gene better.`,
      },
      {
        heading: 'How to read the results',
        body: `- **padj** below the chosen threshold (usually 0.05) = the gene is called **differentially expressed**. An FDR target of 5% concerns the expected false-discovery proportion across repeated experiments under the assumptions of the method. The fraction in any one result table can differ.
- **log2FC** tells direction and size (see [[log2fc]]). Positive = higher in the compared condition.
- **Base mean** is the average normalised count: low values mean few reads and less reliable results.
- An adjusted p-value can be missing when a gene has all zero counts, was independently filtered, or was flagged as an outlier by DESeq2.`,
      },
      {
        heading: 'Which test?',
        body: `- **two conditions**: which genes change in one condition against another. The usual choice.
- **any condition (LRT)**: with three or more conditions, which genes change in at least one of them (likelihood-ratio test). Good for time courses.
- **all pairs**: every comparison at once, see [[all-comparisons]].
- **Change over 1.5- or 2-fold**: asks for a change larger than that, instead of any size. It is stricter, and more correct than cutting the list by fold change afterwards.
- **Batches or pairs**: see [[batches]].`,
      },
      {
        heading: 'How reliable is it?',
        body: `On simulated data with known changes, GBX was compared with DESeq2 1.42 in nine designs: 2, 3 and 4 replicates, unequal groups, four conditions, batches, pairs, outlier samples, the likelihood-ratio test and the fold-change threshold. Fold changes and p-values correlate 0.9999 or more, the lists of significant genes differ by four genes at most (800 against 804), and the same genes are flagged as outliers. The scripts are in the source code (scripts/validation). With very few genes (a plasmid, a phage, a small example) the shared trend cannot be estimated well and the two programs fall back in different ways: small differences are then normal. On real data see [[counting]].`,
      },
      {
        heading: 'Outliers and shrunken fold changes',
        body: `When one sample alone has an extreme count, the gene is marked **outlier** and gets no p-value. **Shrunken** fold changes (in the Excel and PDF files) are pulled towards zero when a gene has few reads: use them to rank genes by size of the change.`,
      },
      {
        heading: 'Without replicates',
        body: `With one sample per condition only fold changes are shown: see [[replicates]].`,
      },
      {
        heading: 'References',
        body: refList('love2014', 'anders2010', 'zhu2019', 'benjamini1995'),
      },
    ],
  },
  {
    id: 'deseq2',
    group: 'Statistics',
    title: 'Built-in test or DESeq2?',
    summary: 'GBX has its own DESeq2-like test, and can also run the real DESeq2 in R when R is installed on your computer.',
    sections: [
      {
        heading: 'The two methods',
        body: `- **GBX built-in**: the published procedure of DESeq2 (negative binomial model, shared dispersion trend, Wald or likelihood-ratio test, Cook's distance, independent filtering, shrunken fold changes) written into GBX. Fast, nothing to install, and practically the same results: see [[differential-expression]].
- **DESeq2 (R)**: the reference package, run on your computer through R with the same design. One difference: with 7 or more replicates DESeq2 replaces outlier counts, while GBX only marks the gene.`,
      },
      {
        heading: 'Which one to use',
        body: `Either gives the same picture. Reviewers know DESeq2 well: for a thesis or a paper you can run it from the Method menu, or export the counts with **Export for DESeq2**. In both cases cite the method: Love, Huber & Anders (2014) *Genome Biology* 15:550.`,
      },
      {
        heading: 'Installing DESeq2',
        body: `1. Install R from cran.r-project.org (free, Windows and macOS).
2. Open R and run \`install.packages("BiocManager")\` and then \`BiocManager::install(c("DESeq2", "apeglm"))\`.
3. Choose **DESeq2 (R)** in the Method menu: GBX finds R by itself. It needs at least two samples per condition.`,
      },
    ],
  },
  {
    id: 'batches',
    group: 'Statistics',
    title: 'Batches and paired samples',
    summary: 'Tell GBX which samples were prepared together, or come from the same culture: the test then removes that difference.',
    sections: [
      {
        heading: 'When to use it',
        body: `- **Batches**: samples extracted or sequenced on different days, by different people or with different kits.
- **Pairs**: the same strain, culture, donor or animal measured in each condition (before and after, tumour and normal).
In the PCA, samples that group by day instead of by condition are a sign of a batch effect.`,
      },
      {
        heading: 'How to set it',
        body: `In the Samples panel tick **Samples come in batches or pairs**, then write the same text (for example day1) for the samples that go together. The model becomes batch + condition, as in DESeq2.`,
      },
      {
        heading: 'What it cannot do',
        body: `If all the controls were prepared on one day and all the treated samples on another, the effect of the day and that of the treatment cannot be told apart by any method. GBX says so and does not run the test.`,
      },
    ],
  },
  {
    id: 'all-comparisons',
    group: 'Statistics',
    title: 'All the pairs of conditions',
    summary: 'With three or more conditions: how many genes change in each comparison, and which ones are shared.',
    sections: [
      {
        heading: 'How to read it',
        body: `The table counts the genes higher (↑) and lower (↓) in the condition of the row against that of the column. Click a number to open the comparison. On the right, tick two or more comparisons to list the genes that are significant in all of them; **same direction only** keeps genes that always go up or always go down.`,
      },
      {
        heading: 'Excel file',
        body: `**Save all as Excel** writes a summary, one sheet with the fold changes of all the comparisons side by side, and one sheet for each comparison.`,
      },
    ],
  },
  {
    id: 'de-checks',
    group: 'Statistics',
    title: 'Checking the model',
    summary: 'Two plots that tell whether the statistical test suits your data.',
    sections: [
      {
        heading: 'Distribution of the p-values',
        body: `A flat histogram with a peak on the left (near 0) is healthy: the flat part is the genes that do not change, the peak those that do. A slope towards the right, or a hill in the middle, suggests a hidden batch or samples that are not independent.`,
      },
      {
        heading: 'Variability of the genes',
        body: `Each dot is the dispersion of a gene, that is how much it varies between replicates beyond the noise of counting. The line is the trend shared by genes with similar expression. The dots should follow the line. For a dispersion of 0.01, replicates vary by about 10%; for 0.1, by about 30%.`,
      },
    ],
  },
  {
    id: 'heatmap',
    group: 'Statistics',
    title: 'Heatmap of the top genes',
    summary: 'Expression of the most significant genes in every sample, as colours: it shows at a glance whether replicates agree.',
    sections: [
      {
        heading: 'How to read it',
        body: `- Rows are genes (the 40 most significant, or the largest changes when there is no test), columns are samples, grouped by condition (coloured bar on top).
- Colours are **z-scores**: for each gene, log2 normalised counts are centred on the gene's mean and divided by its standard deviation. Red = higher than this gene's average, blue = lower. Colours compare samples **within a gene**, not genes with each other.
- Good result: the replicates of a condition share the same colour pattern. A sample that looks like the other condition deserves a check (see [[pca]]).
- Click a cell to open the gene.`,
      },
    ],
  },
  {
    id: 'ma-plot',
    group: 'Statistics',
    title: 'MA plot',
    summary: 'Fold change against mean expression: significant genes stand out from the cloud.',
    sections: [
      {
        heading: 'How to read it',
        body: `- Horizontal axis: mean expression (log scale); vertical axis: log2 fold change.
- Each dot is a gene. Grey dots are not significant; coloured dots are significant (red up, blue down).
- The cloud is wide on the left because genes with few reads have noisy fold changes, and narrow on the right. A significant gene on the right with a modest fold change can be more trustworthy than a large fold change on the far left.
- Click a dot to open the gene.`,
      },
      {
        heading: 'What to check',
        body: `The cloud of non-significant genes should be centred on 0 across the whole range. If it is tilted or shifted (for example most genes above 0), normalisation did not work well: one condition may have much more rRNA or a few hugely expressed genes, and fold changes should be read with care.`,
      },
    ],
  },
  {
    id: 'volcano-plot',
    group: 'Statistics',
    title: 'Volcano plot',
    summary: 'Size of the change against its statistical support: the most interesting genes are top left and top right.',
    sections: [
      {
        heading: 'How to read it',
        body: `- Horizontal axis: log2 fold change (left = lower, right = higher in the compared condition).
- Vertical axis: −log10 of the adjusted p-value: 2 means padj = 0.01, 5 means 0.00001. Higher = stronger evidence.
- The dashed lines mark the significance threshold and a two-fold change.
- Genes high up and far from the centre change a lot **and** reliably. Click a dot to open the gene.`,
      },
      {
        heading: 'Pitfalls',
        body: `- Genes with very few reads can show huge fold changes that are not significant: they stay low in the plot, and that is correct.
- The threshold lines are a convention (padj 0.05, two-fold); a gene just below them is not "unchanged", it just has weaker evidence.
- With only 2–3 replicates per condition many real but modest changes stay below the line: absence from the significant list is not proof that a gene does not change.`,
      },
    ],
  },
  {
    id: 'antisense',
    group: 'RNA-seq',
    title: 'Antisense transcription',
    summary: 'RNA made from the strand opposite to a gene; only stranded libraries can measure it.',
    sections: [
      {
        heading: 'How to read it',
        body: `The **Antisense** column gives, for each gene, the reads on the opposite strand as a percentage of the reads on the gene's own strand. A few percent is common background. Clearly higher values point to an antisense RNA, an overlapping gene on the other strand, or read-through from a neighbouring gene; look at the coverage tracks to tell them apart.`,
      },
      {
        heading: 'Why it matters and pitfalls',
        body: `Antisense RNAs can switch genes off by pairing with their mRNA, so a gene with strong antisense signal may be regulated this way. But the value is only meaningful with a **stranded** library (see [[library-types]]): with unstranded data reads cannot be assigned to a strand. In stranded libraries a background of 1–3% comes from imperfect strand specificity of the kit; compare genes within the same sample, and check that a high value is present in all replicates.`,
      },
    ],
  },
  {
    id: 'unannotated',
    group: 'RNA-seq',
    title: 'Unannotated transcripts',
    summary: 'RNA made from regions where the annotation has no gene: candidate small RNAs, antisense RNAs and long UTRs.',
    sections: [
      {
        heading: 'Why look for them',
        body: `Genome annotations are made mostly by predicting protein-coding genes, so they miss many RNAs: **small regulatory RNAs** (sRNAs, typically 50–300 nt, often between genes), **antisense RNAs** (made from the strand opposite to a gene, which can regulate it), **riboswitches and leaders** (long 5′ UTRs) and transcripts that continue past a gene (**read-through**). RNA-seq shows them as coverage where no gene is drawn.`,
      },
      {
        heading: 'How GBX finds them',
        body: `1. The coverage of every sample is converted to the RNA strand using the library type, normalised per million reads and averaged over all samples.
2. Positions covered by an annotated gene on the same strand are set aside (with an unstranded library, positions covered by a gene on either strand).
3. Stretches of the rest with a mean depth above the threshold and at least the minimum length (100 bp by default) are reported. The automatic threshold is 5 times the typical depth outside genes (or the 90th percentile of that background, if higher), so it adapts to how noisy the libraries are. Contigs with a higher background get a higher threshold.
4. Each region is classified by what is around it.
The resolution is 32 bp: region ends are approximate, so check them on the coverage track before designing anything.`,
      },
      {
        heading: 'The classes',
        body: `- **Intergenic**: between genes and not touching them. The best candidates for new small RNAs or unannotated small genes.
- **Antisense**: overlaps a gene on the other strand by at least half of its length. Needs a stranded library.
- **5′ UTR / leader**: ends where a gene on the same strand starts, so it is probably the start of that gene's mRNA (riboswitches, long leaders).
- **3′ UTR / read-through**: starts where a gene ends: a 3′ UTR or transcription continuing past the gene.
- **Between genes (same strand)**: touches genes on both sides: usually an operon transcribed through the gap.`,
      },
      {
        heading: 'How to read the table',
        body: `- **Depth**: mean coverage per million reads; higher = more abundant and more reliable.
- **Per-condition depth and log2FC**: an exploratory comparison between the conditions chosen in the Differential expression tab (no statistical test is made on these regions).
- **ORF**: the longest open reading frame on the RNA strand. Below about 50 amino acids the region is more likely a non-coding RNA; a long ORF suggests an unannotated protein-coding gene.
- **Context**: the gene it is antisense to, the gene it touches, or the nearest genes on both sides.`,
      },
      {
        heading: 'Pitfalls',
        body: `- Genomic DNA contamination, highly expressed neighbours and mapping artefacts in repeats can all create coverage outside genes. Prefer regions that are present in every replicate (check the coverage tracks) and that have a clear start and end.
- A region is a hypothesis: confirm it by Northern blot, RT-qPCR (clicking a row selects the region, and the side panel can design qPCR primers inside it) or 5′ RACE.
- Export as GFF3 to add the regions to an annotation and count reads on them with other tools.`,
      },
      {
        heading: 'Warning: how reliable these results are',
        body: PREDICTION,
      },
    ],
  },
  {
    id: 'locus-notebook',
    group: 'Genome',
    title: 'Locus notebook: notes attached to coordinates',
    summary: 'Write observations, tags and follow-up tasks on regions of the genome, keep them in the project and share them as files.',
    sections: [
      {
        heading: 'What it does',
        body: `A lab notebook tied to the genome: each note remembers its contig, start and end, a title, free text (several lines are fine), tags (for example *qPCR*, *operon?*) and a status: **Open**, **Follow-up** (something still to do) or **Reviewed**. "Reviewed" is only a workflow label: it does not mean the observation was confirmed experimentally.`,
      },
      {
        heading: 'How to use it',
        body: `- Select a gene or drag over a region, then choose **Note at locus** in the side panel; or open the **Notebook** tab and pin the current selection or the visible window.
- Filter by text, tag or status; **Visible window** keeps only the notes that overlap what you are looking at.
- Click a note to go back to its region. Notes marked *Follow-up* also appear in the [[project-overview]].`,
      },
      {
        heading: 'Keep and share',
        body: `- **Save project** stores the notes inside the .gbx file with the genome.
- **Export filtered TSV** gives a table for Excel (coordinates 1-based, both ends included: a note on bases 1–100 covers the first 100 bases).
- **Share filtered JSON** writes the filtered notes in a file another GBX user can import. **Import notebook JSON** adds them to your notebook.`,
      },
      {
        heading: 'What happens on import',
        body: `GBX first checks that the file was made on the same assembly: contig names, accessions and lengths must match, otherwise nothing is imported (it does not compare the sequences themselves, so two different assemblies with identical names and lengths would not be noticed). Then, note by note: a note identical to one you already have is skipped (*duplicate*); a note with the same identifier but different content is a *conflict* and **your local note is kept**; malformed rows are counted as invalid and skipped. A message reports how many notes were added, skipped and kept.`,
      },
    ],
  },
  {
    id: 'project-overview',
    group: 'Genome',
    title: 'Project overview',
    summary: 'One page with the state of the project: RNA-seq scans, extra evidence, unsaved changes, follow-up notes and recent bookmarks.',
    sections: [
      {
        heading: 'What it shows',
        body: `- **RNA-seq**: how many BAM files have finished scanning and whether any failed, with shortcuts to the samples and to [[qc]].
- **Evidence**: how many user tracks ([[user-tracks]]) and imported regulatory observations ([[regulatory-evidence]]) are loaded.
- **Project**: whether there are annotation edits or notebook changes not yet saved, with a **Save project** button.
- **Follow-up**: the notes marked *Follow-up* in the [[locus-notebook]]; **Recent bookmarks**: the last places you bookmarked. Click any of them to jump there.`,
      },
      {
        heading: 'When to use it',
        body: `When you reopen a project after a few days, to see at a glance what was done and what is left. It computes nothing new: every number comes from the other panels.`,
      },
    ],
  },
  {
    id: 'bookmarks',
    group: 'Genome',
    title: 'Bookmarks',
    summary: 'Save places of the genome with a name and come back to them with one click.',
    sections: [
      {
        heading: 'How to use them',
        body: `Open **Bookmarks** in the top bar and add the current selection or the visible window, giving it a name. Choose a bookmark to jump back. Bookmarks are saved in the .gbx project together with the contig name and length, so a bookmark from another assembly is recognised and not opened in the wrong place. They are also the quickest way to pick the two regions of [[locus-compare]].`,
      },
    ],
  },
  {
    id: 'sample-sheet',
    group: 'RNA-seq',
    title: 'Sample sheet: names and conditions of all BAM files at once',
    summary: 'Export, edit and re-import a small file with the display name and the condition of every loaded BAM.',
    sections: [
      {
        heading: 'Why',
        body: `With 6, 12 or more BAM files, renaming samples and typing conditions one by one is slow and error-prone. The sample sheet does it in one step and can be reused for the same files later.`,
      },
      {
        heading: 'How to use it',
        body: `1. Load the BAM files, then open **Sample sheet** in the Samples tab and choose **Export JSON**.
2. Open the file in a text editor: for each BAM (identified by its file name) change \`name\` (the label shown in GBX) and \`condition\` (the group used by [[differential-expression]]), and save.
3. Choose **Preview import**: GBX shows the changes and applies them only when you press **Apply**.`,
      },
      {
        heading: 'Safety checks',
        body: `The whole file is checked before anything changes. It is refused, with a message naming the problem, if a row lacks a name or condition, if a file name is not among the loaded BAMs, or if two loaded BAMs have the same file name (rename one of the files first). Changing only the names does not change the analysis; changing the conditions changes the groups compared by the differential expression, which is recomputed.`,
      },
    ],
  },
  {
    id: 'reference-audit',
    group: 'RNA-seq',
    title: 'BAM reference check (reference audit)',
    summary: 'For every sequence named in a BAM file, GBX shows which contig of the open genome it was matched to, and why some were excluded.',
    sections: [
      {
        heading: 'Why it matters',
        body: `Reads are only meaningful on the exact sequence they were aligned to. If the BAM was made on a different assembly (another strain, another version), the coverage and the counts land in the wrong places without any visible error. GBX therefore matches each BAM sequence to the genome by **name and length**, never by length alone.`,
      },
      {
        heading: 'Reading the table',
        body: `- **Exact**: the BAM name equals the contig name, accession or accession.version, and the lengths are equal: used.
- **Unversioned**: the BAM uses the accession without version (NZ_ABC01000001 for NZ_ABC01000001.1) and only one contig fits: used.
- **Length mismatch**: the name matches but the length differs: excluded. Almost always a different assembly version; align the reads again to the genome you opened.
- **Ambiguous**: the name fits more than one contig: excluded.
- **Duplicate mapping**: two BAM sequences point to the same contig: both excluded.
- **Unmatched**: no contig with that name (often a plasmid missing from the GenBank file, or contigs renamed by the assembler): excluded.
Reads on excluded sequences are not counted. **Export TSV** saves the table for a methods section or for troubleshooting.`,
      },
    ],
  },
  {
    id: 'shortcuts',
    group: 'Start',
    title: 'Finding functions quickly: analysis finder and shortcuts',
    summary: 'Press Ctrl+K (⌘+K on Mac) and type what you want to do, in English or Italian.',
    sections: [
      {
        heading: 'Analysis finder (Ctrl/⌘+K)',
        body: `The **Analysis** button or Ctrl+K opens a search box listing every analysis and export. Type a few letters (*qual*, *volcano*, *primer*, *copia posizione*): accents and Italian synonyms are understood. ↑ and ↓ choose, Enter opens, Esc closes. The last five commands used appear first.`,
      },
      {
        heading: 'Useful commands',
        body: `- **Copy locus coordinates**: copies the selection, or the visible window when nothing is selected, as *contig:start-end* with 1-based inclusive coordinates, ready to paste in a notebook, a primer tool or an e-mail.
- **Export session provenance**: saves a small JSON file describing the session (genome file and contigs, counting settings, samples and their conditions, BAM reference check, view) to document how a result was obtained. It contains no reads, no notes and no full paths.
- **Focus**: hides the side panels and the tables to give all the space to the genome view; press it again to restore them.`,
      },
      {
        heading: 'Keyboard',
        body: `+ and − zoom, ← → move, 0 shows the whole contig, [ and ] go to the previous/next gene, PageUp/PageDown change contig, / or Ctrl+F search, Ctrl+O open, Ctrl+S save project, F1 or ? open this guide, **Shift+D** switches between the light and the dark look, Esc clears the selection. **Ctrl + and Ctrl −** (⌘ on Mac) make the whole interface larger or smaller, **Ctrl 0** returns to the automatic size (see [[appearance]]).`,
      },
    ],
  },
  {
    id: 'appearance',
    group: 'Start',
    title: 'Appearance: light, dark and interface size',
    summary: 'Switch between the light and the dark look, and make the interface larger or smaller.',
    sections: [
      {
        heading: 'Light and dark',
        body: `The **sun / moon button** at the top right switches between the light and the dark look with one click; **Shift+D** does the same from the keyboard. At first GBX follows your computer (and changes with it in the evening, if the system does); after you press the button it keeps your choice. **Settings → Theme → System** follows the computer again. Images saved from GBX keep a white background in both looks.`,
      },
      {
        heading: 'Interface size (4K and large screens)',
        body: `**Settings → Interface size** makes text, buttons and plots larger or smaller. **Automatic** (the default) enlarges the interface by 1.5× on 4K screens used at 100% system scaling, where normal text would be tiny, and leaves it unchanged on Full HD or when the operating system already scales (for example Windows at 150%). Choose a fixed size (100–200%), or press Ctrl + / Ctrl − (⌘ on Mac), if you prefer: it is remembered on this computer and never stored in projects.`,
      },
    ],
  },
  {
    id: 'locus-compare',
    group: 'Genome',
    title: 'Compare loci',
    summary: 'Put two regions of the open assembly next to each other on a shared base-pair scale.',
    sections: [
      {
        heading: 'Choose two regions',
        body: `Pick two saved bookmarks, or capture the active selection or visible window for either slot. Longer regions occupy more of the lane. The lanes follow ascending genomic coordinates and display annotation segments clipped to each window.`,
      },
      {
        heading: 'Read the results',
        body: `Compare the annotated features, strand and local GC fraction. This comparison does not align sequences or assign homology. Export a TSV with the two windows and the returned annotation coordinates in 1-based inclusive format.`,
      },
      {
        heading: 'When it is useful',
        body: `- Two copies of a similar cluster or operon: are the genes in the same order and orientation?
- A region and its counterpart on a plasmid or another contig.
- Before and after an insertion element or a deletion, using bookmarks you set on each side.
For real sequence similarity (identity, homology) use an alignment tool such as BLAST; GBX compares only positions, annotation and GC.`,
      },
    ],
  },
  {
    id: 'regulatory-evidence',
    group: 'Genome',
    title: 'Regulatory evidence at a locus',
    summary: 'Inspect sequence candidates and imported observations alongside the genome and RNA-seq tracks.',
    sections: [
      {
        heading: 'Read the evidence',
        body: `GBX labels a sequence match as a **candidate**. Imported experimental rows carry the evidence label supplied by the file author. A TFBS or a binding peak alone cannot show whether a factor activates or represses a promoter. RNA-seq coverage provides context. A mapped **transcription start site** (TSS) is distinct from the **translation start** used to describe an RBS.`,
      },
      {
        heading: 'Import and reuse',
        body: `Download the TSV template from **Locus evidence**. Use 1-based inclusive coordinates for TSV rows, a contig name or accession and the exact contig length. Write a method and source on every row. The optional factor, score, p-value and q-value report values supplied by the source. GBX does not recalculate them. Use + or − for TSS and record it as one coordinate. Export BED or use **Show as track** for a snapshot of the imported rows. Save the .gbx project to restore imported evidence with the assembly. Save a separate TSV for use in other projects.`,
      },
      {
        heading: 'Candidates versus evidence',
        body: `GBX keeps two kinds of information apart. **Candidates** are its own predictions from the DNA sequence (promoters, RBS, terminators, operons, motif matches): useful leads, but many are false. **Imported evidence** comes from experiments or the literature (a mapped transcription start site, a ChIP-seq peak, a footprint) and carries the method and source you wrote in the file. A candidate supported by imported evidence and by RNA-seq coverage is much more convincing than any of them alone.`,
      },
    ],
  },
  {
    id: 'operons',
    group: 'Genome',
    title: 'Operons (polycistronic units)',
    summary: 'Neighbouring genes transcribed together on one mRNA; GBX predicts them from the distance between genes and, with RNA-seq, from coverage across the gaps.',
    sections: [
      {
        heading: 'What it is',
        body: `In bacteria, genes that work together are often transcribed from one promoter into a single **polycistronic mRNA**: an operon (for example the *lac* operon). Knowing operons tells you which genes are co-regulated, explains polar effects of mutations, and helps to interpret RNA-seq.`,
      },
      {
        heading: 'How GBX predicts them',
        body: `For every pair of neighbouring genes on the same strand with no gene between them:
1. **With stranded RNA-seq**: GBX measures the mean coverage in the inner part of the gap (ignoring 30 bp at each end, where reads overhang the genes) and compares it with the weaker of the two genes. 30% or more = continuous transcript, same operon; below 10% = the transcript stops, different units.
2. **A strong terminator** (estimated ΔG ≤ −10) in the gap splits the pair.
3. **Otherwise, distance**: genes closer than 40 bp (or overlapping, as in ATGA) are called the same operon. Treat distance-only links as candidates. Intergenic distances vary across organisms and transcription units.
Operons supported by RNA-seq on every link are labelled "RNA-seq", the others "distance".`,
      },
      {
        heading: 'Reading the results',
        body: `In the view, a purple bar under (+ strand) or above (− strand) the genes joins the genes of an operon (solid with RNA-seq support, paler with distance only). The table of neighbouring pairs gives, for each gap, its size, the RNA-seq coverage and the reason for the decision. Operons can change between conditions (internal promoters and terminators): compare the coverage tracks of each condition.`,
      },
      {
        heading: 'Warning: how reliable these results are',
        body: PREDICTION + `

Operon structure also changes with the growth condition: the same genes can be transcribed together in one condition and separately in another {{conway2014}}.`,
      },
      {
        heading: 'References',
        body: refList('salgado2000', 'moreno2002', 'conway2014'),
      },
    ],
  },
  {
    id: 'promoters',
    group: 'Genome',
    title: 'Promoters (σ70, −35 and −10 boxes)',
    summary: 'Candidate binding sites of RNA polymerase with the housekeeping sigma factor σ70, upstream of genes.',
    sections: [
      {
        heading: 'What it is',
        body: `Bacterial RNA polymerase with σ70 recognises two short sequences upstream of the transcription start: the **−35 box** (consensus TTGACA) and the **−10 box** or Pribnow box (consensus TATAAT), separated by a 15–19 bp spacer (17 is optimal). An extra TG just before the −10 box ("extended −10") can replace a weak −35.`,
      },
      {
        heading: 'How GBX finds them',
        body: `In the intergenic region upstream of each gene (up to 300 bp, stopping at the previous gene), GBX looks for −10 boxes with at least 4 of 6 consensus bases (including the conserved A in position 2 and T in position 6) and pairs them with a −35 box at every allowed spacing. Score = matches out of 12, minus 0.5 per base of spacer away from 17, plus 1 for an extended −10; the best candidate scoring at least 8.5 is reported.`,
      },
      {
        heading: 'How much to trust it',
        body: `Real promoters rarely match the consensus perfectly, and AT-rich DNA contains many chance matches, so consensus searches find many false positives and miss weak promoters. Treat them as hints. The best evidence of a promoter is RNA-seq (coverage rising sharply upstream of a gene) or, better, transcription start site mapping (dRNA-seq, 5′ RACE). Promoters of alternative sigma factors (σ54, σ32, σS…) have different motifs: search them with the Motif search.`,
      },
      {
        heading: 'Warning: how reliable these results are',
        body: PREDICTION + `

Only σ70-like promoters are searched: promoters of other sigma factors are not found.`,
      },
      {
        heading: 'References',
        body: refList('hawley1983', 'harley1987', 'sharma2010'),
      },
    ],
  },
  {
    id: 'rbs',
    group: 'Genome',
    title: 'Ribosome binding sites (Shine–Dalgarno)',
    summary: 'A purine-rich sequence a few bases before the start codon, which pairs with the 3′ end of 16S rRNA to start translation.',
    sections: [
      {
        heading: 'How GBX finds them',
        body: `For every CDS, the 4–21 bases before the start codon are compared with the consensus **AGGAGG**. The best match is reported with its distance to the start codon: 5 or 6 matching bases = strong, 4 = weak, fewer = none. Spacing of about 5–9 bases between the site and the start codon is optimal.`,
      },
      {
        heading: 'Why it is useful',
        body: `- A strong RBS at the right distance supports the annotated start codon; a strong site in an odd position may mean the real start is a few codons up- or downstream.
- Genes without an RBS can be **leaderless** (the mRNA starts at the start codon), **translationally coupled** to the previous gene of an operon, or poorly translated.
- Some bacteria (for example Bacteroidetes, many Cyanobacteria) rely little on Shine–Dalgarno sequences: few strong sites there is normal.`,
      },
      {
        heading: 'How much to trust it',
        body: `The search only looks at sequence similarity to AGGAGG in a fixed window. A "none" does not mean the gene is not translated, and a "strong" site does not measure how efficiently it is used: secondary structure of the mRNA, the start codon (ATG > GTG > TTG) and the spacing all matter. Use it to compare genes and to question doubtful start codons, not as an absolute measure.`,
      },
      {
        heading: 'Warning: how reliable these results are',
        body: PREDICTION + `

Many genes are translated without a recognisable Shine-Dalgarno sequence, so "none" does not mean that a gene is not translated.`,
      },
      {
        heading: 'References',
        body: refList('shine1974'),
      },
    ],
  },
  {
    id: 'terminators',
    group: 'Genome',
    title: 'Rho-independent terminators',
    summary: 'A GC-rich hairpin followed by a run of U in the RNA, which makes RNA polymerase stop.',
    sections: [
      {
        heading: 'How GBX finds them',
        body: `After each gene (up to 200 bp, stopping at the next gene), on the gene's strand, GBX looks for an inverted repeat forming a stem of 4–16 bp (G–C, A–U and G–U pairs, at most one mismatch, mostly G–C) with a loop of 3–8 bases, followed within 2 bases by at least 4 T (U in RNA) in 8 bases. The hairpin's stability is estimated (about −3 kcal/mol per G–C pair, −2 per A–U, −1 per G–U, plus a loop penalty); candidates with ΔG ≤ −8 are reported, the most stable first.`,
      },
      {
        heading: 'How much to trust it',
        body: `This is a simplified version of what tools such as TransTermHP or ARNold do, with a rough energy model: very stable hairpins with a long U-tract (ΔG ≤ −12, U-tract ≥ 5) are reliable, weak ones much less. Rho-dependent termination has no clear sequence signal. RNA-seq shows termination as coverage dropping sharply after the hairpin.`,
      },
      {
        heading: 'Warning: how reliable these results are',
        body: PREDICTION + `

Only intrinsic (Rho-independent) terminators are searched; Rho-dependent termination leaves no simple sequence signal.`,
      },
      {
        heading: 'References',
        body: refList('carafa1990', 'kingsford2007'),
      },
    ],
  },
  {
    id: 'motif',
    group: 'Tools',
    title: 'Motif search',
    summary: 'Find a short DNA pattern, such as a regulator binding site, on both strands of the whole genome.',
    sections: [
      {
        heading: 'How to use it',
        body: `Type the motif using IUPAC letters (R = A/G, Y = C/T, W = A/T, S = C/G, K = G/T, M = A/C, B/D/H/V = not A/C/G/T, N = any base), choose how many mismatches to allow and search. Each hit shows where it is relative to the genes: inside a gene, or upstream of the nearest start codon (up to 400 bp). Hits upstream of genes are the interesting ones for regulation.

Examples: LexA box in *E. coli* \`CTGTNNNNNNNNACAG\`; σ54 promoter \`TGGCACNNNNNTTGCW\`; Fur box \`GATAATGATAATCATTATC\` (allow mismatches).`,
      },
      {
        heading: 'Chance matches',
        body: `A motif with n defined bases appears by chance about once every 4ⁿ bases per strand: a 6-base motif about 1,200 times in a 5 Mb genome on both strands. Longer motifs, fewer mismatches and hits upstream of genes are more meaningful.`,
      },
      {
        heading: 'Known sites and matrices',
        body: `With several known sites of the same regulator, open **Or search with known sites** and paste them one per line: GBX builds a position weight matrix (each position scores log2 of the frequency in your sites over the frequency in the genome) and reports the positions that reach the chosen share of the best possible score {{stormo2000}}.`,
      },
      {
        heading: 'Warning: how reliable these results are',
        body: PREDICTION + `

With few sites the matrix is uncertain, and short motifs occur by chance thousands of times in a genome: a match is a candidate, binding has to be shown {{wasserman2004}}.`,
      },
      {
        heading: 'References',
        body: refList('stormo2000', 'wasserman2004'),
      },
    ],
  },
  {
    id: 'genome-map',
    group: 'Genome',
    title: 'Circular genome map',
    summary: 'The whole chromosome or plasmid at a glance: genes on both strands, GC content and GC skew.',
    sections: [
      {
        heading: 'How to read it',
        body: `- **Outer scale**: position along the sequence, starting at the top and going clockwise. The highlighted arc is the region shown in the main view; click anywhere on the map to move there.
- **Two gene rings**: + strand outside, − strand inside, coloured by feature type, or by fold change (red higher, blue lower, grey not significant) once the Differential expression test has been run.
- **GC content**: bars outward where GC is above the average of the sequence, inward where it is below. Long stretches with unusual GC are often genomic islands, prophages or other acquired DNA.
- **GC skew**: green outward = more G than C on the + strand, pink inward = more C. In many bacteria the skew changes sign at the **origin** (oriC) and at the **terminus** of replication, splitting the chromosome into two halves; genes tend to be on the leading strand.`,
      },
      {
        heading: 'Tips',
        body: `Linear contigs of a draft assembly are drawn as circles too: the ends then meet at the top without being joined. Save the map as SVG to edit it for a figure.`,
      },
      {
        heading: 'The "This sequence" summary',
        body: `Next to the map GBX lists the length, GC content, number of features on each strand and the share of the sequence covered by protein-coding genes (85–90% is typical for bacteria; much less suggests a partial annotation). It also gives the positions of the minimum and maximum of the **cumulative GC skew**: on a complete circular chromosome the minimum is close to the origin of replication and the maximum to the terminus. Click a position to go there. The estimate is meaningless on plasmids, short contigs and draft assemblies; check it against the position of *dnaA*, normally next to the origin.`,
      },
    ],
  },
  {
    id: 'codon-usage',
    group: 'Genome',
    title: 'Codon usage: RSCU, CAI, ENC, GC3',
    summary: 'Which synonymous codons a genome prefers, and how much each gene follows that preference.',
    sections: [
      {
        heading: 'Why it matters',
        body: `Most amino acids are encoded by several codons. Genomes do not use them equally: the choice reflects the GC content of the genome (mutation bias) and, in highly expressed genes, selection for codons read by abundant tRNAs. Codon usage helps to recognise highly expressed genes, genes acquired from other organisms (horizontal transfer), and to choose codons when expressing a gene in another host.`,
      },
      {
        heading: 'The measures',
        body: `- **GC3**: GC content at the third codon position, the most free to vary. It follows the genome GC content closely; a gene with a very different GC3 may come from another organism.
- **RSCU** (relative synonymous codon usage): how often a codon is used compared with its synonyms. 1 = used as expected if all synonyms were equal; 2 = twice as often; 0 = never used.
- **CAI** (codon adaptation index, Sharp & Li 1987): from 0 to 1, how similar a gene's codons are to those of highly expressed genes. GBX uses the ribosomal proteins as the reference set when the genome has at least 10, otherwise all genes. A high CAI indicates codon usage similar to that reference set. Expression depends on the condition and should be measured separately.
- **ENC** (effective number of codons, Wright 1990): from 20 (one codon per amino acid, extreme bias) to 61 (all codons used equally). Short genes give unreliable values.`,
      },
      {
        heading: 'Reading the results',
        body: `- **Atypical** genes have GC3 more than 2 standard deviations from the mean, or CAI more than 2 SD below it. Together with an unusual GC content, a mobile element nearby or a tRNA at one end, this points to horizontal gene transfer (genomic islands, prophages). Very lowly expressed genes can also look atypical.
- **Wright plot** (ENC vs GC3): the curve is the ENC expected from GC content alone. Genes far below the curve have a codon bias beyond mutation pressure, typical of highly expressed genes.
- **CAI vs GC3**: ribosomal proteins (orange) sit at the top; outliers (red) are the atypical genes.`,
      },
      {
        heading: 'References',
        body: refList('sharp1987', 'wright1990'),
      },
    ],
  },
  {
    id: 'orfs',
    group: 'Genome',
    title: 'Open reading frames (ORFs) missing from the annotation',
    summary: 'Long stretches from a start codon to a stop codon that the annotation does not include: candidates for missed genes.',
    sections: [
      {
        heading: 'How GBX finds them',
        body: `On both strands and in all six frames, GBX looks for stretches that begin with ATG, GTG or TTG and end at the first stop codon, at least the chosen number of codons long (100 by default). ORFs ending at the stop codon of an annotated CDS are left out (they are the gene itself, possibly with another start). Each remaining ORF is described by its relation to annotated genes, its Shine–Dalgarno site, its GC3 and, with stranded RNA-seq, the coverage on its strand.`,
      },
      {
        heading: 'How to judge a candidate',
        body: `- **Coding score**: GBX compares the ORF's codons with the codon usage of this genome's annotated genes and with what base composition alone would give (the average log-likelihood ratio per codon). It is shown as a percentile of the annotated genes: around 50% the ORF "speaks" like a typical gene of this genome, below 5% it does not. The summary gives the score's accuracy on your genome (AUC: how often an annotated gene scores higher than an ORF hidden in another frame of a gene); on a real 175 kb bacterial contig annotated with Prokka it was 0.91. Highly expressed and horizontally acquired genes can score low because their codon usage differs.
- **Length**: in random sequence, ORFs longer than about 100 codons are uncommon (rarer still in AT-rich genomes, where stop codons are frequent; more frequent in GC-rich ones).
- **RBS**: a Shine–Dalgarno site 5–9 bases before the start supports translation.
- **GC3** close to the genome's genes suggests a real coding sequence.
- **RNA-seq coverage** on the ORF strand shows that the region is transcribed.
- **Relation**: ORFs inside a gene on the same strand in another frame are usually "shadow" ORFs created by the real gene; antisense ORFs are often shadows too. Intergenic ORFs with an RBS and coverage are the best candidates.
- Confirm by comparing the protein with databases (BLASTP at NCBI): click the row, copy the region's translation from the side panel.`,
      },
    ],
  },
  {
    id: 'user-tracks',
    group: 'Genome',
    title: 'Your own tracks: BED, bedGraph, WIG and VCF files',
    summary: 'Show results from other tools (peaks, signals, regions, mutations) under the genome, aligned with the genes and the RNA-seq coverage.',
    sections: [
      {
        heading: 'What you can load',
        body: `- **BED** (.bed): regions, for example ChIP-seq or Term-seq peaks, transcription start sites, regions predicted by another program. Drawn as boxes, blue on the + strand, pink on the − strand, grey without strand. The name is written inside the box when it fits.
- **bedGraph** (.bedgraph, .bdg) and **WIG** (.wig): a number along the genome, for example ChIP-seq enrichment, Ribo-seq or Term-seq coverage, conservation scores. Drawn as a bar plot; when zoomed out each bar shows the most extreme value in that stretch (the highest peak, or the deepest dip for negative values such as log2 ratios), so short features stay visible. Negative values are drawn below a zero line.
- **VCF** (.vcf): mutations from a variant caller (Snippy, breseq, bcftools, GATK). Each variant is a lollipop coloured by its effect; the height shows the share of reads carrying it. See [[variants]].
- Compressed files (.gz) are read too.`,
      },
      {
        heading: 'How to load them',
        body: `Open a genome first, then drag the files onto the window, or use **Tracks ▾ → Load a track file**. In the same menu you can hide or remove each track. Point at a track to read its values.`,
      },
      {
        heading: 'Pitfalls',
        body: `- The first column (sequence name) must match the genome's records: GBX accepts the record name, the accession with or without version (NZ_ABC01000001 or NZ_ABC01000001.1) and, for single-record genomes, names like "chr" or "1". Names that match nothing are listed in the Tracks menu: their lines are not shown.
- BED and bedGraph count positions from 0 (the first base is 0), VCF and WIG from 1. GBX converts them, so a BED region 0–100 is shown as bases 1–100.
- The track must be made on the same genome version you opened: coordinates from another assembly fall in the wrong place without any warning.`,
      },
    ],
  },
  {
    id: 'variants',
    group: 'Genome',
    title: 'Variants (VCF): mutations and their effect on genes',
    summary: 'GBX reads the mutations in a VCF file and tells, for each one, what it does to the gene it falls in.',
    sections: [
      {
        heading: 'What a VCF file is',
        body: `A VCF is the standard output of variant callers: one line per difference between your reads (for example a mutant or an evolved strain) and the reference genome, with position, reference base(s) (REF), new base(s) (ALT), quality and often the read depth (DP) and the share of reads with the variant (AF). Make it with the same genome file you open in GBX, for example with Snippy or breseq.`,
      },
      {
        heading: 'How the effect is computed',
        body: `GBX applies the change to the gene sequence and translates it with the genome's genetic code (table 11 for bacteria, or the one written in the CDS):
- **synonymous** (green): the codon changes but the amino acid does not (silent).
- **missense** (orange): one amino acid is replaced, for example p.Glu70Lys = glutamate 70 becomes lysine.
- **nonsense** (red): a stop codon appears, the protein is truncated.
- **frameshift** (red): an insertion or deletion not multiple of 3 shifts the reading frame; everything after it is wrong and a premature stop usually follows.
- **start lost** / **stop lost** (red): the start codon is destroyed, or the stop codon disappears and the protein is extended.
- **start changed** (orange): the start codon becomes another codon that can still start translation (for example ATG to GTG or CTG); the protein is the same but usually less is made.
- **in-frame insertion / deletion** (orange): amino acids are added or removed without shifting the frame.
- **upstream** (purple): up to 300 bases before the start of a gene, where the promoter and the ribosome binding site are; such changes can alter how much the gene is expressed.
- **non-coding gene**: inside a tRNA, rRNA or ncRNA. **intergenic** (grey): far from any gene.
- **REF mismatch**: the reference base written in the VCF is not the base of this genome at that position, so the VCF was made on a different assembly; GBX does not compute an effect and warns you.

A line with several alternative alleles (ALT = A,T) gives one row per allele, each with its own frequency (from INFO AF, or from the AD read counts of the first sample).`,
      },
      {
        heading: 'How reliable it is',
        body: `On a real bacterial genome the effects matched an independent calculation with Biopython for every variant tested. The effect describes the DNA change, not its biological importance: a missense change can be harmless, an upstream change can be decisive. Check quality: low depth (under ~10 reads), low frequency or a FILTER other than PASS suggest sequencing errors; frequencies around 50% in a haploid bacterium suggest a mixed population or a repeated region (reads from two copies mapped to one place). Variants in repeated regions (IS elements, rRNA operons) are often false.`,
      },
      {
        heading: 'Using the table',
        body: `The **Variants** tab lists every variant: filter by effect ("Changes the protein" keeps only those that alter the amino acid sequence), gene, minimum frequency and explicit PASS (a dot means filters were not applied); click a row to see it in the view with the gene selected. **Export CSV** saves the filtered table with the effects for Excel or R.`,
      },
    ],
  },
  {
    id: 'similarity',
    group: 'Tools',
    title: 'Similar sequences (BLAST-like search)',
    summary: 'Find genes similar to the chosen ones — paralogs in the same genome, orthologs in other open genomes — computed by GBX on this computer, like BLAST but with nothing to install.',
    sections: [
      {
        heading: 'How to start',
        body: `- Tick genes in the **Genes** list (or **Select from a list…**), then **Find similar** in the selection bar, or right-click a gene → **Find similar proteins** / **Find similar DNA**.
- Or open the **Similar sequences** tab and **paste** one or more sequences (FASTA or plain): GBX recognises protein and DNA by itself.
- Choose where to search: every open genome is listed (open more with **+ Genome**). The search runs on your computer: no data leaves it, no internet needed.`,
      },
      {
        heading: 'Protein or DNA',
        body: `- **Protein** (like **blastp**): the proteins of the chosen genes against all the proteins (CDS) of the searched genomes. Best for finding homologous genes, even between distant species, because the protein changes less than the DNA.
- **DNA** (like **blastn**): the gene sequences against the whole genomes, both strands, including regions without annotated genes. Best for close relatives, rRNA, IS elements, repeats, or to see if a stretch of DNA is present.`,
      },
      {
        heading: 'Reading the results',
        body: `Results are grouped by query; click a hit to see it in the genome (GBX switches to the right genome tab), ▸ shows the alignment.
- **Identity**: share of identical positions in the alignment. Orthologs between related species are often above 50–70 % (protein); paralogs can be much lower.
- **Query covered**: how much of your gene is in the alignment. A high identity on a short stretch can be just a shared domain: look at both numbers.
- **E-value**: how many hits this good you would expect **by chance** in the searched genomes. Below 1e-5 is usually a real similarity; below 1e-50 is a very strong one. The E-value depends on the size of what you search.
- **Bits**: the alignment score in a unit that does not depend on the database size; higher is better.
- The gene itself is hidden by default (it is always its own best hit).`,
      },
      {
        heading: 'What you can do with the hits',
        body: `**Select hits here** ticks the hit genes of the genome shown (framed in amber in the view, ready to be saved or compared); **Save hits FASTA** saves the hit proteins (or genes) of all genomes as one multi-FASTA, for example to build a tree in MEGA; **Save table** saves every hit with its numbers as Excel.`,
      },
      {
        heading: 'How reliable it is',
        body: `GBX uses the same method and scoring as NCBI BLAST (word seeds, BLOSUM62 with gaps 11/1 for proteins, +2/−3 with gaps 5/2 for DNA, Smith–Waterman alignment, Karlin–Altschul E-values). Tested against BLAST+ 2.12 on 200 E. coli proteins searched in Salmonella: the best hit was the same for every protein, the scores within ~1.5 %, and 95 % of BLAST's hits were found (the others had E-values near the threshold). For a publication, confirm key results with BLAST at NCBI.
- Very large searches (thousands of genes against several genomes) take minutes; BLAST+ itself is faster for whole-proteome comparisons.`,
      },
    ],
  },
  {
    id: 'references',
    group: 'Start',
    title: 'Methods and references',
    summary: 'The papers behind every method of GBX, with links. Cite them, together with GBX, when you report results obtained with that method.',
    sections: [
      {
        heading: 'How to use this list',
        body: `GBX reimplements published methods; it does not replace the original papers. When a result of yours rests on one of them, cite the paper of the method as well as GBX ([[cite]]). Each link opens the article at its publisher. Operons, promoters, ribosome binding sites, terminators, motifs, transcript ends and unannotated transcripts are calculated by the program, not observed: write "predicted" in your text.`,
      },
      ...allReferences(),
    ],
  },
  {
    id: 'cite',
    group: 'Start',
    title: 'How to cite GBX',
    summary: 'If GBX helped your work, please cite it in your article, thesis or report.',
    sections: [
      {
        heading: 'Citation',
        body: `Milani C *et al.* GBX: an offline desktop workbench for curating bacterial genomes and exploring RNA-seq data. Version 1.3. https://github.com/CMU-unipr/GBX
- An article describing GBX is in preparation; until it is published, cite the software as above, with the version you used (Settings shows it). GitHub's "Cite this repository" button gives the citation in other formats.
- Please also cite the methods that GBX reimplements when you report their results: featureCounts (Liao *et al.*, 2014) for read counts, DESeq2 (Love *et al.*, 2014) for differential expression, BLAST (Altschul *et al.*, 1997) for similarity searches, SantaLucia (1998) for primer melting temperatures.`,
      },
    ],
  },
  {
    id: 'genome-tabs',
    group: 'Start',
    title: 'Several genomes at once',
    summary: 'Open more genomes in tabs, like the sheets of a workbook, and switch between them without closing anything.',
    sections: [
      {
        heading: 'Tabs',
        body: `Click **+ Genome** (next to the colour legend, or after the tabs) or simply **Open file** again: the new genome opens in its own tab above the view and the others stay open, each with its own samples, tracks, selection and position. Click a tab to switch; **×** closes that genome. Opening a file that is already open just shows its tab.
- Search similar genes across the open genomes in the **Similar sequences** tab.
- A project file (.gbx) saves the genome shown and its samples; save one project per genome.`,
      },
    ],
  },
  {
    id: 'primers',
    group: 'Tools',
    title: 'Designing primers',
    summary: 'GBX proposes primer pairs for qPCR or PCR, with their structures, annealing temperature and every product they could give on the genome.',
    sections: [
      {
        heading: 'Choose the purpose',
        body: `Open **Criteria** in the Primers box of a gene or region:
- **qPCR (SYBR)**: a product of 70–200 bp inside the gene.
- **qPCR with probe (TaqMan)**: the same, plus a probe between the primers with a Tm 7–11 °C higher, no G at its 5′ end and more C than G.
- **PCR inside the gene**: a longer product, for a gel or for sequencing.
- **PCR of the whole gene**: the primers lie outside the gene, so the product contains all of it.
Under **More settings** you can enter the salt, Mg²⁺, dNTP and primer concentrations of your own reaction: the temperatures depend on them.`,
      },
      {
        heading: 'What the numbers mean',
        body: `- **Tm** (melting temperature): the temperature at which half of the primer is bound. The two primers should differ by 2–3 °C at most. Nearest-neighbour model (SantaLucia 1998).
- **Anneal at**: a first temperature to try with Taq, 3 °C below the lower Tm, with a gradient around it. High-fidelity polymerases often need more: follow their maker. **Details** also gives the optimum calculated with the formula of Rychlik (1990).
- **Hairpin**, **self-dimer**, **dimer**: a primer folded on itself, two copies of it, or the two primers together. **ΔG** says how stable the structure is (more negative = more stable) and **Tm** when it melts. GBX rejects structures that melt above 47 °C and dimers stronger than −9 kcal/mol. Structures that include the 3′ end are the worst, because the polymerase can extend them. **Structures** draws them.
- **GC %** and **G/C at the 3′ end**: 40–60%, and one to three G or C among the last five bases.`,
      },
      {
        heading: 'Is it specific?',
        body: `GBX compares each primer with every position of the open genome, on both strands. A site counts when it has up to 5 mismatches and at most one of them in the last five bases (the criteria of Primer-BLAST). Then it lists **every product** that the two primers could give, with size, position, gene and mismatches: click one to see it. **1 product** means that only your target should be amplified. Only the open genome is checked: for samples with other organisms, search the primers in NCBI Primer-BLAST too.`,
      },
      {
        heading: 'Using the results',
        body: `**Show** draws the primers in the view, **Copy** gives names and sequences for the order, **PDF report** writes everything on paper: oligos to order, structures, products, the amplicon with the primers marked, criteria and references. For many genes at once, select them in the Genes list and press **Primers** (Excel and PDF). Always confirm primers in the lab: a single peak in the melting curve and an efficiency of 90–110%.`,
      },
      {
        heading: 'References',
        body: refList('santalucia1998', 'untergasser2012'),
      },
    ],
  },
  {
    id: 'export',
    group: 'Tools',
    title: 'Exporting sequences, tables and the genome report',
    summary: 'One window for every file about the whole genome: all genes, all proteins, regions between genes, tables, annotation and a PDF report.',
    sections: [
      {
        heading: 'Where it is',
        body: `Press **Export** at the top, or search "export" in Analysis. Each button saves one file for the whole genome. To save only some genes, tick them in the **Genes** list and use the buttons of the list.`,
      },
      {
        heading: 'Sequences',
        body: `**All genes, DNA**: one entry per gene, protein-coding and RNA genes. **All coding sequences**: only CDS. **All proteins**: the amino acids of every CDS; pseudogenes are left out. **Regions before each gene**: the DNA before the start of each gene, up to the length you choose (300 bp is a common choice), stopping at the previous gene; this is where promoters and binding sites of regulators usually are. **Regions between genes**: every stretch with no annotated gene. Every entry name says where the sequence comes from.`,
      },
      {
        heading: 'Annotation and report',
        body: `**GenBank** keeps everything, with your changes. **GFF3** is for other programs (IGV, JBrowse, featureCounts) and includes the sequence. The **Genome report (PDF)** lists size, GC content, number of sequences and N50, genes by type, coding density, CDS lengths, start and stop codons, codon use, and a map of the largest sequence. All numbers are counted from the annotation in your file: GBX does not predict genes or functions here.`,
      },
    ],
  },
  {
    id: 'db-search',
    group: 'Tools',
    title: 'Searching the genes in your own database',
    summary: 'Compare every gene of the genome with a FASTA file of yours, or with another open genome, and get the best hit per gene.',
    sections: [
      {
        heading: 'How to use it',
        body: `Search "database" in Analysis. Choose **My FASTA file** (many sequences in one file; proteins or DNA, GBX recognises which) or **Another open genome**. Press **Search**. Everything runs on this computer: nothing is sent online. With a protein file the proteins of the genome are compared; with a DNA file the DNA of the genes. If you ticked some genes first, you can search only those.`,
      },
      {
        heading: 'Thresholds',
        body: `**E-value** is the number of matches this good expected by chance: smaller is stricter. The default, 1e-30, keeps only clear homologs; 1e-5 is a common loose choice. **Identity** is the share of identical positions in the alignment. **Gene covered** is the share of your gene that is aligned: asking for 70% or more avoids hits that share only one domain.`,
      },
      {
        heading: 'Results',
        body: `One row per gene with its **best hit**; "+2" opens the next hits (up to 5). **Save as Excel** writes four sheets: best hit per gene, all hits, genes without hit, settings. **Save BLAST table** writes the 12 standard columns (outfmt 6) for other programs. **Select genes with a hit** ticks them in the Genes list and highlights them in the view.`,
      },
      {
        heading: 'Comparing two genomes',
        body: `With **Another open genome**, a gene is called **shared** when it and its hit choose each other as best hit in both directions (reciprocal best hit), the usual quick way to pair orthologs. Genes without a clear partner include unique genes and members of gene families. To list the genes found only in the other genome, switch to it and run the search from there.`,
      },
      {
        heading: 'Limits',
        body: `The search is built into GBX (seeded Smith-Waterman, BLOSUM62 for proteins); scores and E-values follow the same statistics as BLAST but can differ slightly. Checked against NCBI blastp (4,318 *E. coli* K-12 proteins against the 4,452 of *Salmonella* Typhimurium LT2, E ≤ 1e-5): the same genes have a hit in 99% of cases (3,616 in both, 21 only GBX, 13 only BLAST, all weak), the best hit is the same for 98.8%, and identities agree (r = 0.999). At the default 1e-30 GBX is slightly stricter (3,276 genes against 3,327). It is several times slower than BLAST. During a search GBX shows how many genes are done and the time left, and **Stop** cancels it. It uses all the processor cores but one (change this in **Settings > Processor**); a whole genome takes seconds to minutes against a small database and much longer against Swiss-Prot, where searching only the ticked genes is the quick way. A similar sequence suggests a similar function, it does not prove it. DNA translated against proteins (blastx) is not available yet.`,
      },
      {
        heading: 'References',
        body: refList('smith1981', 'henikoff1992', 'karlin1990', 'altschul1997', 'tatusov1997', 'moreno2008'),
      },
    ],
  },
  {
    id: 'undo',
    group: 'Tools',
    title: 'Undo and redo of annotation changes',
    summary: 'Every feature you add, change or delete can be undone.',
    sections: [
      {
        heading: 'How',
        body: `Press **Ctrl+Z** (⌘Z on Mac) or the **Undo** button at the bottom; **Ctrl+Y** or Ctrl+Shift+Z does the change again. Up to 50 changes per genome are remembered until the genome is closed. Read counts are recomputed after each step. Select a region by typing coordinates with "coordinates" in Analysis.`,
      },
    ],
  },
  {
    id: 'transcription-units',
    group: 'Tools',
    title: 'Transcription units and UTRs from RNA-seq',
    summary: 'Which genes are transcribed together, and about where each transcript begins and ends.',
    sections: [
      {
        heading: 'What you see',
        body: `A **transcription unit** is one gene transcribed alone or several genes transcribed together in one RNA (an operon, a polycistronic transcript). GBX groups the genes as in the **Operons** tab (distance between genes, terminators, and RNA-seq coverage across each gap). Then, where the reads are deep enough, it follows the coverage outside the genes to estimate the **5′ UTR** (from the start of the transcript to the first start codon) and the **3′ UTR** (after the last stop codon). In the genome view these appear as thin teal lines next to the genes; a dashed line means the coverage continued up to the limit of the search.`,
      },
      {
        heading: 'How it is estimated',
        body: `The coverage of all the samples is followed away from the genes in steps of 32 bp while it stays above 20% of the mean coverage of the unit. The search stops at the next gene (on the same strand if the library is stranded) or after 600 bp. Units with fewer than about 5 reads of depth get no estimate. Where a transcript start is found, GBX also looks for a −35/−10 promoter right there (from 70 bp before to 40 bp after the estimated start): these are marked **at RNA-seq start** in the Promoters tab and are the candidates with the best support.`,
      },
      {
        heading: 'Limits',
        body: `These ends are **approximate**. Standard RNA-seq loses reads at the very ends of transcripts and cannot tell a true start from a processed RNA. Exact transcription start sites need dRNA-seq or Cappable-seq, or 5′ RACE for single genes. A transcript that runs into the next gene is reported with "≥". Use the Excel file (button **Save as Excel**) to get all units, operons, promoters, ribosome binding sites and terminators in one workbook, or **Export GFF3** to load them in other programs.`,
      },
      {
        heading: 'Warning: how reliable these results are',
        body: PREDICTION + `

Promoters marked "at RNA-seq start" combine two uncertain estimates (a start known to about 32 bp and a consensus match): they are the best candidates, not confirmed promoters.`,
      },
      {
        heading: 'References',
        body: refList('conway2014', 'sharma2010', 'ettwiller2016', 'salgado2000'),
      },
    ],
  },
  {
    id: 'databases',
    group: 'Tools',
    title: 'Databases: public ones and yours',
    summary: 'Download a public protein database with one click, or add a FASTA file of yours, to search the genes of your genome in it.',
    sections: [
      {
        heading: 'Where it is',
        body: `Open **Databases** from the first page of GBX (the card "Reference databases"), from Analysis (search "databases"), or from the link in "Search the genes in my database". Each card says what the database contains, its terms of use and how to cite it.`,
      },
      {
        heading: 'Downloading',
        body: `GBX does not include any database. For **UniProtKB/Swiss-Prot**, **TCDB** and **MEROPS**, press **Download**: GBX fetches the file from the official site and keeps it in the folder shown at the bottom of the page (Documents/GBX/databases). "How big is it?" asks the site for the size and the date before you download. **VFDB** and **CARD** do not allow programs to fetch their files, or need unpacking: open their download page, save the file, and press **Add the downloaded file**. Only the request for the file goes online; your sequences never do.`,
      },
      {
        heading: 'Updates',
        body: `GBX never updates a database by itself, so your results do not change without you knowing. **Check for a new release** compares the date of your file with the one on the site and offers the download if the site is newer. The release date of the database you used is written in the Excel results.`,
      },
      {
        heading: 'Which one',
        body: `**Your own FASTA** (proteins of a related strain, a list of genes of interest) is often the most useful. **Swiss-Prot** gives reviewed names and functions; it is large, so a whole genome takes a while. **TCDB** finds transporters, **MEROPS** peptidases, **VFDB** virulence factors, **CARD** antibiotic resistance (academic use only; companies need written permission).`,
      },
      {
        heading: 'What a hit means',
        body: `A hit says that a gene resembles a database entry. It suggests a function; it is not an annotation and it does not replace the dedicated tool of each database. When you publish, cite the database (button **How to cite**) and state its release date.`,
      },
      {
        heading: 'References',
        body: refList('uniprot2025', 'merops2018', 'tcdb2021', 'vfdb2022', 'card2023', 'blum2025'),
      },
    ],
  },
  {
    id: 'expression-heatmap',
    group: 'Tools',
    title: 'Plot of the selected genes and Excel with all units',
    summary: 'See several genes in every sample at once, and save all the expression values in one workbook.',
    sections: [
      {
        heading: 'Plot selected genes',
        body: `Tick the genes in the **Genes** list (or paste a list of locus tags with "Select from a list"), open **RNA-seq > Gene expression** and press **Plot selected**. Each row is a gene, each column a sample; samples are grouped by condition. **Z-score** compares each gene with its own mean (red = more, blue = less), so it shows patterns across samples; **Level** shows how much each gene is expressed. Up to 60 genes; save as SVG or PNG.`,
      },
      {
        heading: 'All units (Excel)',
        body: `**Export… > Excel with all units** saves one workbook with a sheet for raw counts, normalised counts (as DESeq2), CPM with TMM (as edgeR), CPM, TPM and RPKM of all genes in all samples, a sheet with the samples, and one explaining each unit. Use raw counts for statistical tests in other programs; TPM or RPKM to compare different genes; normalised counts to compare one gene between samples.`,
      },
      {
        heading: 'Domains of several genes',
        body: `With genes ticked, **Domains (online)** in the Genes list asks InterPro for the stored domains of each protein and saves one Excel file. Only a fingerprint of each protein is sent, not the sequence; proteins that InterPro does not know are listed as new.`,
      },
    ],
  },
  {
    id: 'check-primers',
    group: 'Tools',
    title: 'Checking primers you already have',
    summary: 'Paste one or two primers from a paper or from the freezer: GBX tells whether they work on this genome.',
    sections: [
      {
        heading: 'How to use it',
        body: `Press **Check my primers** in the Primers box, or search "check primers" in Analysis. Write the sequences 5′→3′ (spaces, dashes and lower case are fine) and press **Check**. You get the Tm, the structures, the annealing temperature, all the sites and all the products up to 5 kb. With one primer alone you see where it binds.`,
      },
      {
        heading: 'Reading the answer',
        body: `**No product** can mean that the strain has a different sequence, that the primers do not face each other, or that a tail was added to the primer: remove the tail and check only the part that binds the genome. **Several products** is normal for genes in many copies, such as rRNA.`,
      },
    ],
  },
  {
    id: 'online-search',
    group: 'Tools',
    title: 'BLAST and protein domains',
    summary: 'From a gene, search the open genomes on your computer, the NCBI databases, or the protein domains of InterPro and Pfam.',
    sections: [
      {
        heading: 'Which BLAST?',
        body: `- **blastp**: protein against proteins. The usual choice to understand what a protein is.
- **tblastn**: protein against translated DNA. Finds genes that nobody annotated.
- **blastn**: DNA against DNA. For very similar sequences and for RNA genes.
- **blastx**: translated DNA against proteins. For DNA that may code for a protein, also with sequencing errors.
**Open genomes** searches only the genomes open in GBX, on your computer. The **NCBI** buttons open the BLAST page in your browser with the sequence already written: check the database and press BLAST there.`,
      },
      {
        heading: 'Protein domains',
        body: `**InterPro and Pfam** shows the known domains and their position. GBX first sends only a fingerprint of the protein (MD5), from which the sequence cannot be read: InterPro answers at once if it already knows the identical protein, as for most published genomes. Otherwise you can start a full **InterProScan**, which takes some minutes.`,
      },
      {
        heading: 'What leaves your computer',
        body: `Nothing, until you press one of these buttons. NCBI receives the sequence of the gene. A full InterProScan sends the protein and your e-mail address to EMBL-EBI, which asks for one with every job. Do not use them for sequences that must stay confidential.`,
      },
    ],
  },
  {
    id: 'figures',
    group: 'Tools',
    title: 'Saving figures',
    summary: 'Every plot can be saved as an image for slides, reports and papers.',
    sections: [
      {
        heading: 'What can be saved',
        body: `- **The locus view** with all its tracks: **Save image** above the view writes a PNG at three times the screen resolution, exactly what you see (zoom and arrange it first; one track per condition makes figures cleaner).
- **Volcano and MA plots, PCA, the correlation heatmap and the expression chart of a gene**: **SVG** or **PNG** buttons next to each plot.`,
      },
      {
        heading: 'SVG or PNG?',
        body: `**SVG** is a vector image: it stays sharp at any size and every element (points, labels, axes) can be edited in Inkscape, Illustrator or PowerPoint. Use it for papers and posters. **PNG** is a picture made of pixels, simple to paste anywhere. Figures follow the current theme: switch to the light theme in Settings for white backgrounds.`,
      },
    ],
  },
  {
    id: 'editing',
    group: 'Tools',
    title: 'Editing the annotation',
    summary: 'Add new features (for example a small RNA or a promoter you found), correct existing ones, and save everything as a GenBank file.',
    sections: [
      {
        heading: 'Adding a feature',
        body: `Select the region (Shift+drag in the view, or click a row in the Unannotated transcripts, ORF or Operons & regulation tables), then **Add feature here** in the side panel. Choose the type (CDS, ncRNA, regulatory, misc_feature…), the strand, and add qualifiers. Promoters, terminators and ribosome binding sites are written as **regulatory** features with a /regulatory_class (promoter, terminator, ribosome_binding_site), as the INSDC rules require; GBX fills this in when you start from the Operons & regulation tables. Useful qualifiers: **locus_tag** (a unique name), **product** or **note**, and **inference** to say how you found it (for example "RNA-seq coverage, GBX").`,
      },
      {
        heading: 'Changing or deleting',
        body: `Select a gene and press **Edit** in the side panel: you can change its type, coordinates, strand and qualifiers, or delete it. Coordinates are 1-based and inclusive, as in GenBank. Saving new coordinates for a joined (multi-part) feature replaces it with a simple location. A CDS whose length is not a multiple of 3 is allowed but flagged.`,
      },
      {
        heading: 'Saving',
        body: `Changes are kept in memory and shown at once in every panel; RNA-seq counts are recomputed in the background. The status bar shows how many changes are not saved yet. **Save annotation (GenBank)** (Analysis menu, or the status bar) writes all records, with sequences and every feature and qualifier, to a new GenBank file; the original file is never overwritten. GBX's writer was checked by writing and reading back real GenBank files, including joined locations, with identical features.`,
      },
      {
        heading: 'Good practice',
        body: `Keep the original file, give new features unique locus tags (for example your strain prefix plus a number), and record the evidence in /inference or /note so that colleagues know which features were predicted and which were confirmed.`,
      },
    ],
  },
  {
    id: 'projects',
    group: 'Tools',
    title: 'Projects',
    summary: 'A .gbx project file remembers the genome, the BAM files, their conditions, the settings and where you were.',
    sections: [
      {
        heading: 'Using projects',
        body: `Press **Save project** (Ctrl+S) and choose where to save it; open it later like any file. If you move the project together with its data files, GBX also looks for the files next to the project.`,
      },
    ],
  },
];

export const GLOSSARY: [string, string][] = [
  ['Alignment', 'Finding where a sequencing read comes from in the genome.'],
  ['BAM / BAI', 'Binary file of aligned reads, and its index for fast access.'],
  ['Base mean', 'Average normalised count of a gene across samples.'],
  ['CDS', 'Coding sequence: the part of a gene translated into protein.'],
  ['CAI', 'Codon adaptation index: similarity of a gene\u2019s codons to those of highly expressed genes (0–1).'],
  ['Codon', 'Three bases that encode one amino acid or a stop.'],
  ['Contig', 'A continuous assembled sequence.'],
  ['Coverage / depth', 'Number of reads covering a base.'],
  ['CPM', 'Counts per million counted reads.'],
  ['Dispersion', 'How much a gene’s expression varies between replicates beyond chance sampling.'],
  ['ENC', 'Effective number of codons: 20 = strong codon bias, 61 = none.'],
  ['FDR', 'False discovery rate: expected share of false positives among called genes.'],
  ['Fragment', 'The piece of RNA/DNA sequenced; in paired-end data both reads come from one fragment.'],
  ['Frameshift', 'A shift of the reading frame inside a gene.'],
  ['BED / bedGraph / WIG', 'Text files of regions (BED) or values along the genome (bedGraph, WIG) made by other tools.'],
  ['Missense', 'A mutation that replaces one amino acid with another.'],
  ['Nonsense', 'A mutation that creates a stop codon and truncates the protein.'],
  ['VCF', 'Variant Call Format: the standard file of mutations found by variant callers.'],
  ['GC content', 'Share of G and C bases.'],
  ['Locus tag', 'Unique identifier of a gene in a genome annotation.'],
  ['log2FC', 'Base-2 logarithm of the fold change: 1 = 2×, −1 = half.'],
  ['MAPQ', 'Mapping quality: confidence that a read is placed correctly.'],
  ['Multi-mapping read', 'A read that fits equally well in more than one place.'],
  ['ORF', 'Open reading frame: a stretch without stop codons in one frame.'],
  ['padj', 'P-value adjusted for testing many genes.'],
  ['Operon', 'Neighbouring genes transcribed together into one mRNA.'],
  ['RSCU', 'Relative synonymous codon usage: 1 = a codon used as often as its synonyms.'],
  ['Paired-end', 'Sequencing both ends of each fragment.'],
  ['Promoter', 'DNA region where RNA polymerase binds to start transcription (−35 and −10 boxes in bacteria).'],
  ['RBS', 'Ribosome binding site (Shine–Dalgarno sequence) before the start codon.'],
  ['Replicate', 'An independent sample of the same condition.'],
  ['RPKM / FPKM', 'Reads (fragments) per kilobase of gene per million reads.'],
  ['Size factor', 'Scaling factor that corrects for sequencing depth in the test.'],
  ['Stranded library', 'A library that keeps the information on the RNA strand.'],
  ['Strand (+/−)', 'One of the two DNA strands; genes on + are read left to right.'],
  ['sRNA', 'Small regulatory RNA, usually 50–300 nt, often encoded between genes.'],
  ['Terminator', 'Signal that stops transcription; rho-independent ones are a GC-rich hairpin and a U-tract.'],
  ['TPM', 'Transcripts per million: length-corrected, sums to one million per sample.'],
  ['UTR', 'Untranslated region: part of an mRNA before the start codon (5′) or after the stop codon (3′).'],
];

export function topic(id: string): HelpTopic | undefined {
  return TOPICS.find((t) => t.id === id);
}
