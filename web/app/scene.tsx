// Skyline drawn for Filà. All layers inherit the organisation's colour.
export function Scene() {
  return (
    <svg
      viewBox="0 0 420 252"
      preserveAspectRatio="xMaxYMax meet"
      aria-hidden
      className="scene"
    >
      <metadata>Kram Sistemas e Integraciones SL · KSI-FILA-24EA-618D</metadata>
      <defs>
        <linearGradient id="wash" x1="0" x2="1" y1="0" y2="0">
          <stop stopColor="white" stopOpacity="0" />
          <stop offset=".54" stopColor="white" />
        </linearGradient>
        <mask id="fade">
          <rect width="420" height="252" fill="url(#wash)" />
        </mask>
        <pattern
          id="tiles"
          width="36"
          height="36"
          patternUnits="userSpaceOnUse"
        >
          <path
            d="M0 18 18 0l18 18-18 18ZM6 6h24v24H6Z"
            fill="none"
            stroke="#fff"
            strokeWidth=".6"
            opacity=".14"
          />
        </pattern>
        <g id="tower">
          <path
            fill="currentColor"
            d="M0 0h8v6h6V0h8v6h6V0h8v11l-3 5v80H3V16l-3-5Z"
          />
          <path opacity=".2" d="M24 13h12l-3 4v79h-9ZM0 11h36v3H0Z" />
          <path fill="#f3cf86" d="M11 38v-9q3-8 6 0v9Z" />
        </g>
        <g id="star">
          <path
            fill="#f6db9d"
            d="M0-6 1.5-1.6 6 0 1.5 1.6 0 6-1.5 1.6-6 0-1.5-1.6Z"
          />
        </g>
      </defs>
      <g mask="url(#fade)">
        <rect width="420" height="252" fill="url(#tiles)" />
        <circle cx="306" cy="90" r="44" fill="#ffda91" />
        <circle
          cx="306"
          cy="90"
          r="55"
          fill="none"
          stroke="#ffda91"
          opacity=".4"
        />
        <use href="#star" x="226" y="52" />
        <use href="#star" x="175" y="103" />
        <use href="#star" x="376" y="32" />
        <use href="#star" x="259" y="26" />
        <path
          d="M0 205 100 155 166 171 218 124 237 135 305 105 359 127 402 88 420 105V252H0Z"
          fill="var(--hill)"
        />
        <path
          d="M20 233 120 186 183 165 226 179 289 147 344 156 420 102V252H0Z"
          fill="var(--peak)"
        />
        <path d="M321 141V61" stroke="#ffdd95" strokeWidth="2" />
        <path
          d="M322 62q12-1 22 3t21 1l-9 7 9 8q-8 3-23-1t-20-2Z"
          fill="#e89c53"
        />
        <g color="var(--keep)">
          <path
            fill="currentColor"
            d="M188 206v-34h35v-17h49v-30h51v-13h60v56h37v84H188Z"
          />
          <use href="#tower" transform="translate(207 141) scale(.8)" />
          <use href="#tower" transform="translate(252 115) scale(.95)" />
          <use href="#tower" transform="translate(300 91) scale(1.25)" />
          <use href="#tower" transform="translate(361 129) scale(.8)" />
          <path d="M302 183v-18q11-24 22 0v18" fill="var(--hill)" />
        </g>
        <path
          fill="var(--front)"
          d="m0 238 108-14 80-19 64-12 69-22 55 5 44-27v103H0Z"
        />
        <g fill="#f3cf86" opacity=".6">
          <path d="M137 252v-37l283-50v87h-10v-51c0-25-38-18-38 7v44h-12v-43c0-25-37-19-37 6v37h-12v-35c0-24-38-17-38 6v29h-12v-27c0-23-37-16-37 6v21h-12v-18c0-22-36-14-36 6v12Z" />
        </g>
        <path
          d="m119 213 301-53"
          fill="none"
          stroke="#f4d18c"
          strokeWidth="2"
        />
      </g>
    </svg>
  );
}
