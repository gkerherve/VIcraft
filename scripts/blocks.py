"""Writes the blocks listed below into engine/catalogue.json. python3 scripts/blocks.py
A line: kind | title | symbol | inputs | outputs | what it does. An input is
name:type, with =default, and {A,B} for the names of its choices."""
import json, os, re
FILE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "engine", "catalogue.json")

TEXT = """
# Constants
c_pi | Pi | π | | π:dbl | 3.14159…
c_2pi | 2 Pi | 2π | | 2π:dbl | A full turn in radians.
c_e | Euler's Number | e | | e:dbl | 2.71828…, the base of the natural logarithm.
c_inf | Infinity | ∞ | | ∞:dbl | Larger than every number.
c_nan | Not a Number | NaN | | NaN:dbl | No number. A curve has a gap there.
c_eps | Machine Epsilon | ε | | ε:dbl | The smallest step a DBL can make at 1.
c_light | Speed of Light | c | | c:dbl | 299 792 458 m/s.
c_planck | Planck Constant | h | | h:dbl | 6.62607015e−34 J s.
c_boltzmann | Boltzmann Constant | kB | | kB:dbl | 1.380649e−23 J/K.
c_avogadro | Avogadro Constant | NA | | NA:dbl | 6.02214076e23 per mol.
c_charge | Elementary Charge | q | | q:dbl | 1.602176634e−19 C.
c_gas | Gas Constant | R | | R:dbl | 8.314462618 J/(mol K).
c_gravity | Gravitational Constant | G | | G:dbl | 6.6743e−11 m³/(kg s²).
c_faraday | Faraday Constant | F | | F:dbl | 96 485.33 C/mol.
c_electron | Electron Mass | me | | me:dbl | 9.10938e−31 kg.
# Numeric
sign | Sign | ± | x:N | sign:D | −1, 0 or 1.
trunc | Round Toward Zero | trunc | x:N | whole:D | Drops the decimals.
frac | Fractional Part | frac | x:N | fraction:D | What stands after the decimal point.
cbrt | Cube Root | ∛x | x:N | ∛x:D | The cube root, also of numbers below 0.
round_to | Round To Multiple | ≈n | x:N, step:dbl=1 | rounded:D | To the nearest multiple of the step.
scale2 | Scale By Power Of 2 | x2ⁿ | x:N, n:dbl=1 | x2ⁿ:D | Multiplies by 2 n times.
# Trigonometric
asin | Inverse Sine | asin | x:N | asin x:D | The angle, in radians, with this sine.
acos | Inverse Cosine | acos | x:N | acos x:D | The angle, in radians, with this cosine.
atan | Inverse Tangent | atan | x:N | atan x:D | The angle, in radians, with this tangent.
sec | Secant | sec | x:N | sec x:D | 1 / cos x.
csc | Cosecant | csc | x:N | csc x:D | 1 / sin x.
cot | Cotangent | cot | x:N | cot x:D | 1 / tan x.
asec | Inverse Secant | asec | x:N | asec x:D | The angle with this secant.
acsc | Inverse Cosecant | acsc | x:N | acsc x:D | The angle with this cosecant.
acot | Inverse Cotangent | acot | x:N | acot x:D | The angle with this cotangent, from 0 to π.
sincos | Sine & Cosine | sin cos | x:N | sin x:D, cos x:D | Both at once.
sinc | Sinc | sinc | x:N | sinc x:D | sin(x) / x, and 1 at 0.
hypot | Hypotenuse | √x²+y² | x:N, y:N | length:D | The square root of x² + y².
deg2rad | Degrees To Radians | °→rad | degrees:N | radians:D | Multiplies by π/180.
rad2deg | Radians To Degrees | rad→° | radians:N | degrees:D | Multiplies by 180/π.
wrap_angle | Wrap Angle | ±π | radians:N | wrapped:D | The same angle between −π and π.
# Hyperbolic
sinh | Hyperbolic Sine | sinh | x:N | sinh x:D | (eˣ − e⁻ˣ) / 2.
cosh | Hyperbolic Cosine | cosh | x:N | cosh x:D | (eˣ + e⁻ˣ) / 2.
tanh | Hyperbolic Tangent | tanh | x:N | tanh x:D | sinh x / cosh x.
sech | Hyperbolic Secant | sech | x:N | sech x:D | 1 / cosh x.
csch | Hyperbolic Cosecant | csch | x:N | csch x:D | 1 / sinh x.
coth | Hyperbolic Cotangent | coth | x:N | coth x:D | 1 / tanh x.
asinh | Inverse Hyperbolic Sine | asinh | x:N | asinh x:D | The number with this hyperbolic sine.
acosh | Inverse Hyperbolic Cosine | acosh | x:N | acosh x:D | The number with this hyperbolic cosine.
atanh | Inverse Hyperbolic Tangent | atanh | x:N | atanh x:D | The number with this hyperbolic tangent.
# Exponential
exp2 | Power Of 2 | 2ˣ | x:N | 2ˣ:D | 2 to the power of x.
exp10 | Power Of 10 | 10ˣ | x:N | 10ˣ:D | 10 to the power of x.
expm1 | Exponential Minus 1 | eˣ−1 | x:N | eˣ−1:D | Exact also for very small x.
log2 | Logarithm Base 2 | log₂ | x:N | log₂ x:D | How often 2 goes into x as a factor.
ln1p | Natural Logarithm Of 1+x | ln 1+x | x:N | ln(1+x):D | Exact also for very small x.
logb | Logarithm Base B | logb | x:N, base:dbl=10 | log x:D | The logarithm to any base.
root | N-th Root | ⁿ√x | x:N, n:dbl=3 | root:D | The number that gives x when multiplied by itself n times.
logistic | Logistic Function | S | x:N | y:D | 1 / (1 + e⁻ˣ): rises from 0 to 1.
to_db | Linear To Decibels | →dB | amplitude:N | dB:D | 20 log₁₀ of an amplitude.
from_db | Decibels To Linear | dB→ | dB:N | amplitude:D | The amplitude for so many decibels.
# Discrete Math
gcd | Greatest Common Divisor | gcd | x:N, y:N | gcd:D | The largest whole number that divides both.
lcm | Least Common Multiple | lcm | x:N, y:N | lcm:D | The smallest number that both divide.
mod | Modulo | mod | x:N, y:N | x mod y:D | What is left of a division, never with another sign than y.
rem | Remainder | rem | x:N, y:N | remainder:D | What is left of a division, with the sign of x.
factorial | Factorial | n! | n:N | n!:D | 1 · 2 · 3 … n.
binomial | Binomial Coefficient | n k | n:N, k:N | n over k:D | In how many ways k of n things can be picked.
permutations | Permutations | nPk | n:N, k:N | arrangements:D | In how many ways k of n things can be put in a row.
is_prime | Prime Number? | p? | x:dbl | prime?:bool | Whether only 1 and the number itself divide it.
factors | Prime Factors | 2·3·5 | x:dbl | factors:[dbl] | The primes whose product is x.
primes | Prime Numbers Up To N | 2,3,5 | N:i32 | primes:[dbl] | All primes up to N.
# Special Functions
gamma | Gamma Function | Γ | x:N | Γ(x):D | (x − 1)! for whole numbers, smooth between.
ln_gamma | Logarithm of Gamma | ln Γ | x:N | ln Γ(x):D | For x where Γ itself is too large.
digamma | Digamma | ψ | x:N | ψ(x):D | The slope of ln Γ.
beta | Beta Function | B | a:N, b:N | B:D | Γ(a) Γ(b) / Γ(a + b).
gamma_inc | Incomplete Gamma | P(a,x) | a:N, x:N | P(a,x):D | The part of Γ(a) up to x, from 0 to 1.
erf | Error Function | erf | x:N | erf x:D | From −1 to 1.
erfc | Complementary Error Function | erfc | x:N | erfc x:D | 1 − erf x, exact also where that is tiny.
bessel_j | Bessel Function J | Jₙ | n:N, x:N | Jₙ(x):D | First kind, of whole order n.
bessel_y | Bessel Function Y | Yₙ | n:N, x:N | Yₙ(x):D | Second kind, of whole order n.
bessel_i | Modified Bessel Function I | Iₙ | n:N, x:N | Iₙ(x):D | Modified, first kind, of whole order n.
bessel_k | Modified Bessel Function K | Kₙ | n:N, x:N | Kₙ(x):D | Modified, second kind, of whole order n.
sin_int | Sine Integral | Si | x:N | Si(x):D | The area under sin(t)/t from 0 to x.
cos_int | Cosine Integral | Ci | x:N | Ci(x):D | For x above 0.
exp_int | Exponential Integral | Ei | x:N | Ei(x):D | The area under eᵗ/t up to x.
elliptic_k | Elliptic Integral K | K(m) | m:N | K:D | Complete, first kind; m is k².
elliptic_e | Elliptic Integral E | E(m) | m:N | E:D | Complete, second kind; m is k².
chebyshev | Chebyshev Polynomial | Tₙ | n:N, x:N | Tₙ(x):D | Of degree n.
legendre | Legendre Polynomial | Pₙ | n:N, x:N | Pₙ(x):D | Of degree n.
hermite | Hermite Polynomial | Hₙ | n:N, x:N | Hₙ(x):D | Of degree n, as physicists write it.
laguerre | Laguerre Polynomial | Lₙ | n:N, x:N | Lₙ(x):D | Of degree n.
# Formula
formula | Formula | f(x) | formula:str=a*sin(x)+b, x:N, a:dbl=1, b:dbl=0, c:dbl=0 | y:D | Works out a formula you write, for a number or a whole array. + − * / ^ %, < > == && ||, if(c, t, f), pi, e, and sin, exp, ln, log, sqrt, abs, round, min, max, atan2, mod…
formula_plot | Plot Formula | y=f(x) | formula:str=sin(x)/x, from:dbl=-10, to:dbl=10, points:i32=500 | X:[dbl], Y:[dbl], curve:{[dbl],[dbl]} | The points of a formula of x. Wire “curve” to an XY graph.
formula_xy | Formula Of X And Y | f(x,y) | formula:str=sin(x)*cos(y), X:[dbl], Y:[dbl] | table:[[dbl]] | A table with the formula at each X and Y, for an intensity graph.
find_zero | Find Zero | f=0 | formula:str=cos(x)-x, start:dbl=0, end:dbl=1 | zero:dbl | Where the formula of x is 0. Its sign must differ at the start and the end.
all_zeros | Find All Zeros | f=0 ⋯ | formula:str=sin(x), start:dbl=0, end:dbl=10 | zeros:[dbl] | All places in the range where the formula of x crosses 0.
minimum | Find Minimum | min f | formula:str=x^2-2*x, start:dbl=-10, end:dbl=10 | x:dbl, minimum:dbl | Where in the range the formula of x is lowest. For the highest, put a minus before it.
minimum_many | Minimum of Several Variables | min f⃗ | formula:str=(x0-1)^2+(x1-2)^2, start:[dbl] | x:[dbl], minimum:dbl | Goes downhill from the start. The formula has x0, x1…, one for each starting value.
ode | Solve Differential Equations | dy/dt | formulas:[str], start values:[dbl], t start:dbl=0, t end:dbl=10, steps:i32=500 | t:[dbl], y:[[dbl]] | One formula for the slope of each of y0, y1…; they may use t and all the y. Row k of the table is yk.
# Linear Algebra
mat_mul | Matrix Multiply | A×B | A:[[dbl]], B:[[dbl]] | A×B:[[dbl]] | Rows times columns.
mat_vec | Matrix × Vector | A×v | A:[[dbl]], v:[dbl] | A×v:[dbl] | Rows times the vector.
dot | Dot Product | a·b | a:[dbl], b:[dbl] | a·b:dbl | The sum of the products.
cross | Cross Product | a×b | a:[dbl], b:[dbl] | a×b:[dbl] | A vector at right angles to both; for vectors of three.
outer | Outer Product | a⊗b | a:[dbl], b:[dbl] | table:[[dbl]] | Every number of a times every number of b.
unit_vector | Unit Vector | v/|v| | v:[dbl] | unit:[dbl], length:dbl | The same direction with length 1.
solve | Solve Linear Equations | Ax=b | A:[[dbl]], b:[dbl] | x:[dbl] | The x for which A·x = b; the best one, if there are more equations than unknowns.
inverse | Inverse Matrix | A⁻¹ | A:[[dbl]] | A⁻¹:[[dbl]] | The matrix that undoes A.
pseudo_inverse | Pseudoinverse | A⁺ | A:[[dbl]] | A⁺:[[dbl]] | As near to an inverse as there is, for any shape.
det | Determinant | det | A:[[dbl]] | det A:dbl | 0 if the matrix has no inverse.
trace | Trace | tr | A:[[dbl]] | trace:dbl | The sum of the diagonal.
mat_rank | Matrix Rank | rank | A:[[dbl]] | rank:i32 | How many rows say something new.
mat_norm | Matrix Norm | ‖A‖ | A:[[dbl]], kind:i32=0{Frobenius,Largest column sum,Largest row sum,Largest singular value} | norm:dbl | How large the matrix is.
mat_cond | Condition Number | cond | A:[[dbl]] | condition:dbl | How much errors can grow when it is solved.
eigen | Eigenvalues and Vectors | λ v | A:[[dbl]] | values:[dbl], vectors:[[dbl]] | For a symmetric matrix, largest first. Each column is a vector.
eigen_any | Eigenvalues of Any Matrix | λ | A:[[dbl]] | real:[dbl], imaginary:[dbl] | Also those that are complex.
lu | LU Factorization | L U | A:[[dbl]] | L:[[dbl]], U:[[dbl]], P:[[dbl]] | P·A = L·U.
qr | QR Factorization | Q R | A:[[dbl]] | Q:[[dbl]], R:[[dbl]] | A = Q·R, the columns of Q at right angles.
cholesky | Cholesky Factorization | L Lᵀ | A:[[dbl]] | L:[[dbl]] | A = L·Lᵀ, for a symmetric positive definite matrix.
svd | Singular Value Decomposition | U S V | A:[[dbl]] | U:[[dbl]], S:[dbl], V:[[dbl]] | A = U·S·Vᵀ.
mat_power | Matrix Power | Aⁿ | A:[[dbl]], n:i32=2 | Aⁿ:[[dbl]] | The matrix times itself n times.
mat_exp | Matrix Exponential | eᴬ | A:[[dbl]] | eᴬ:[[dbl]] | As the series of e, with matrices.
kronecker | Kronecker Product | A⊗B | A:[[dbl]], B:[[dbl]] | A⊗B:[[dbl]] | B, once for every number of A.
identity | Identity Matrix | I | size:i32=3 | I:[[dbl]] | Ones on the diagonal.
diag | Diagonal Matrix | diag | diagonal:[dbl] | A:[[dbl]] | These numbers on the diagonal, else 0.
diag_of | Get Diagonal | ⋱ | A:[[dbl]] | diagonal:[dbl] | The numbers on the diagonal.
# Fitting
fit_poly | Polynomial Fit | aₙxⁿ | X:[dbl], Y:[dbl], order:i32=2 | coefficients:[dbl], fit:[dbl], R²:dbl | The best polynomial of this order; the coefficient of x⁰ comes first.
fit_exp | Exponential Fit | a·eᵇˣ | X:[dbl], Y:[dbl], with offset:bool=false | a:dbl, b:dbl, offset:dbl, errors:[dbl], fit:[dbl], R²:dbl | y = a·exp(b·x) + offset.
fit_power | Power Fit | a·xᵇ | X:[dbl], Y:[dbl] | a:dbl, b:dbl, errors:[dbl], fit:[dbl], R²:dbl | y = a·xᵇ.
fit_log | Logarithm Fit | a+b ln | X:[dbl], Y:[dbl] | a:dbl, b:dbl, errors:[dbl], fit:[dbl], R²:dbl | y = a + b·ln x.
fit_gauss | Gaussian Peak Fit | ∧ | X:[dbl], Y:[dbl] | height:dbl, center:dbl, sigma:dbl, offset:dbl, errors:[dbl], fit:[dbl], R²:dbl | One peak on a flat ground. For several, use Peak Fit.
fit_formula | Nonlinear Curve Fit | fit f | X:[dbl], Y:[dbl], formula:str=a*exp(-x/b)+c, first guess:[dbl] | values:[dbl], errors:[dbl], fit:[dbl], R²:dbl | Fits any formula of x with the unknowns a, b, c, d, f, g, h, k; one first guess for each.
fit_linear | General Linear Fit | ΣcₖHₖ | H:[[dbl]], Y:[dbl] | coefficients:[dbl], errors:[dbl], fit:[dbl], R²:dbl | The best sum of the rows of H.
fit_robust | Robust Line Fit | ⟋ ° | X:[dbl], Y:[dbl] | slope:dbl, intercept:dbl, fit:[dbl], R²:dbl | A line that points far off do not pull away (Theil–Sen).
fit_quality | Goodness of Fit | R² | Y:[dbl], fit:[dbl] | R²:dbl, RMSE:dbl, SSE:dbl, residuals:[dbl] | How well a fit describes the data.
# Interpolation
interpolate | Interpolate 1D | ∙╱∙ | X:[dbl], Y:[dbl], x:N, method:i32=1{Nearest,Linear,Cubic spline,Smooth (no overshoot)}, outside:i32=0{NaN,Hold the end values,Go on} | y:D | The value between the points.
resample | Resample Evenly | ∙∙∙ | X:[dbl], Y:[dbl], points:i32=500, method:i32=2{Nearest,Linear,Cubic spline,Smooth (no overshoot)} | X new:[dbl], Y new:[dbl] | The same curve at even steps of X.
interpolate_poly | Polynomial Interpolation | Pₙ | X:[dbl], Y:[dbl], x:N | y:D | The one polynomial through all points. For more than ten points use a spline.
threshold | Threshold 1D Array | ⊣y | array:[dbl], y:dbl | index:dbl | At which index, with a fraction, the array first crosses y. NaN if it does not.
interpolate_index | Interpolate 1D Array | [i,f] | array:[dbl], index:N | value:D | The value at an index with a fraction.
interpolate_2d | Interpolate 2D | ▦ | table:[[dbl]], row:dbl, column:dbl | value:dbl | The value between four neighbours of a table.
# Integration & Differentiation
area_steps | Numeric Integration | ∫ | Y:[dbl], dt:dbl=1, method:i32=1{Trapezoidal,Simpson} | area:dbl | The area under samples at even steps.
area_xy | Integrate X And Y | ∫dx | X:[dbl], Y:[dbl] | area:dbl | The area under points at any X.
area_formula | Integrate Formula | ∫f | formula:str=exp(-x^2), from:dbl=0, to:dbl=1 | area:dbl | The area under a formula of x.
slope_xy | Derivative Of X And Y | dy/dx | X:[dbl], Y:[dbl] | dY/dX:[dbl] | The slope at each point.
slope_formula | Derivative Of Formula | f′ | formula:str=sin(x), x:N | slope:D | The slope of a formula at x.
second_diff | Second Derivative | d²y | Y:[dbl], dt:dbl=1 | d²Y/dt²:[dbl] | How the slope changes.
arc_length | Arc Length | ⌒ | X:[dbl], Y:[dbl] | length:dbl | How long the curve through the points is.
diff | Differences | Δ | Y:[dbl] | ΔY:[dbl] | Each number minus the one before; one fewer than there were.
cumsum | Cumulative Sum | Σ… | X:[dbl] | sums:[dbl] | The sum so far, at each number.
cumprod | Cumulative Product | Π… | X:[dbl] | products:[dbl] | The product so far, at each number.
array_product | Multiply Array Elements | Π | X:[dbl] | product:dbl | All numbers multiplied.
# Statistics
median | Median | x̃ | X:[dbl] | median:dbl | The one in the middle.
mode | Mode | mode | X:[dbl] | mode:dbl, times:i32 | The value that comes most often.
variance | Variance | σ² | X:[dbl] | sample:dbl, population:dbl | The mean square distance from the mean.
std_error | Standard Error | σ/√n | X:[dbl] | standard error:dbl | How uncertain the mean is.
spread | Range | ↔ | X:[dbl] | range:dbl, min:dbl, max:dbl | From the smallest to the largest.
percentile | Percentile | % | X:[dbl], percent:N | value:D | So many percent of the numbers are below it.
quartiles | Quartiles | ¼½¾ | X:[dbl] | lower:dbl, median:dbl, upper:dbl, distance:dbl | They cut the sorted numbers into four equal parts.
skewness | Skewness | skew | X:[dbl] | skewness:dbl | Above 0: a longer tail to the right.
kurtosis | Kurtosis | kurt | X:[dbl] | kurtosis:dbl | 3 for a normal distribution; more with heavy tails.
moment | Moment About Mean | mₙ | X:[dbl], order:i32=2 | moment:dbl | The mean of (x − mean) to this power.
mean_geo | Geometric Mean | ⁿ√Π | X:[dbl] | mean:dbl | For growth rates.
mean_harm | Harmonic Mean | n/Σ | X:[dbl] | mean:dbl | For speeds.
mean_weighted | Weighted Mean | Σwx | X:[dbl], weights:[dbl] | mean:dbl, std dev:dbl | Some numbers count more.
mean_trimmed | Trimmed Mean | x̄ ✂ | X:[dbl], percent left out:dbl=20 | mean:dbl | Without the smallest and the largest.
mad | Median Absolute Deviation | MAD | X:[dbl] | MAD:dbl | A spread that outliers do not change.
zscore | Standardize | z | X:[dbl] | z:[dbl], mean:dbl, std dev:dbl | Mean 0 and standard deviation 1.
normalise | Normalize 0 To 1 | 0…1 | X:[dbl] | scaled:[dbl] | The smallest becomes 0, the largest 1.
rank_values | Ranks | 1 2 3 | X:[dbl] | ranks:[dbl] | 1 for the smallest; equal ones share.
covariance | Covariance | cov | X:[dbl], Y:[dbl] | covariance:dbl | How two rows of numbers go together.
correlation | Correlation | r | X:[dbl], Y:[dbl] | r:dbl, p:dbl, rank r:dbl | From −1 to 1; p tells how likely chance gives that. Rank r is Spearman's.
cov_matrix | Covariance Matrix | cov▦ | rows:[[dbl]] | covariance:[[dbl]], correlation:[[dbl]] | Every row with every other.
confidence | Confidence Interval | ├x̄┤ | X:[dbl], percent:dbl=95 | low:dbl, mean:dbl, high:dbl | Where the true mean lies, with this confidence.
t_test_one | T Test, One Sample | t₁ | X:[dbl], expected mean:dbl=0 | t:dbl, p:dbl, degrees of freedom:dbl | Is the mean another than expected? Small p: yes.
t_test_two | T Test, Two Samples | t₂ | X:[dbl], Y:[dbl], kind:i32=0{Different variances,Equal variances,Paired} | t:dbl, p:dbl, degrees of freedom:dbl | Do two means differ? Small p: yes.
f_test | F Test | F | X:[dbl], Y:[dbl] | F:dbl, p:dbl | Do two variances differ? Small p: yes.
chi2_test | Chi Square Test | χ² | observed:[dbl], expected:[dbl] | χ²:dbl, p:dbl, degrees of freedom:dbl | Do the counts differ from those expected? Small p: yes.
anova | ANOVA, One Way | F▦ | groups:[[dbl]] | F:dbl, p:dbl, between:dbl, within:dbl | Do the means of several groups differ? One group in each row.
# Probability
normal_pdf | Normal Density | ∩ | x:N, mean:dbl=0, std dev:dbl=1 | density:D | The bell curve.
normal_cdf | Normal Distribution | Φ | x:N, mean:dbl=0, std dev:dbl=1 | probability:D | The part below x.
normal_inv | Inverse Normal | Φ⁻¹ | probability:N, mean:dbl=0, std dev:dbl=1 | x:D | Below which x lies this part.
t_cdf | T Distribution | T | t:N, degrees of freedom:dbl=10 | probability:D | The part below t.
t_inv | Inverse T | T⁻¹ | probability:N, degrees of freedom:dbl=10 | t:D | Below which t lies this part.
chi2_cdf | Chi Square Distribution | Χ² | x:N, degrees of freedom:dbl=10 | probability:D | The part below x.
chi2_inv | Inverse Chi Square | Χ²⁻¹ | probability:N, degrees of freedom:dbl=10 | x:D | Below which x lies this part.
f_cdf | F Distribution | F(x) | x:N, numerator:dbl=5, denominator:dbl=10 | probability:D | The part below x.
f_inv | Inverse F | F⁻¹ | probability:N, numerator:dbl=5, denominator:dbl=10 | x:D | Below which x lies this part.
exp_cdf | Exponential Distribution | 1−e | x:N, mean:dbl=1 | probability:D | Waiting times.
weibull_cdf | Weibull Distribution | Wb | x:N, shape:dbl=2, scale:dbl=1 | probability:D | How long things last.
binomial_p | Binomial Distribution | Bin | hits:dbl, tries:dbl=10, chance:dbl=0.5 | exactly:dbl, at most:dbl | How likely are so many hits.
poisson_p | Poisson Distribution | Poi | events:dbl, mean:dbl=5 | exactly:dbl, at most:dbl | How likely are so many events.
rand_uniform | Uniform Random Numbers | ⚄… | samples:i32=100, min:dbl=0, max:dbl=1 | numbers:[dbl] | All equally likely.
rand_normal | Gaussian Random Numbers | ⚄∩ | samples:i32=100, mean:dbl=0, std dev:dbl=1 | numbers:[dbl] | Bell-shaped, like most noise.
rand_exp | Exponential Random Numbers | ⚄e | samples:i32=100, mean:dbl=1 | numbers:[dbl] | Times between chance events.
rand_poisson | Poisson Random Numbers | ⚄P | samples:i32=100, mean:dbl=5 | numbers:[dbl] | Counts of chance events.
rand_whole | Random Whole Number | ⚄ | min:i32=1, max:i32=6 | number:i32 | Like a die.
shuffle | Shuffle | ⤮ | X:[dbl] | shuffled:[dbl] | The same numbers in a random order.
# Polynomial
poly_value | Polynomial Evaluation | P(x) | P:[dbl], x:N | P(x):D | The coefficient of x⁰ comes first, in all these blocks.
poly_add | Add Polynomials | P+Q | P:[dbl], Q:[dbl] | P+Q:[dbl] | Coefficient by coefficient.
poly_mul | Multiply Polynomials | P·Q | P:[dbl], Q:[dbl] | P·Q:[dbl] | Every term with every other.
poly_div | Divide Polynomials | P/Q | P:[dbl], Q:[dbl] | quotient:[dbl], remainder:[dbl] | P = quotient · Q + remainder.
poly_slope | Polynomial Derivative | P′ | P:[dbl] | P′:[dbl] | The slope as a polynomial.
poly_area | Polynomial Integral | ∫P | P:[dbl] | ∫P:[dbl] | The area as a polynomial, 0 at 0.
poly_roots | Polynomial Roots | P=0 | P:[dbl] | real:[dbl], imaginary:[dbl] | All roots, also the complex ones.
poly_from_roots | Polynomial From Roots | (x−r) | roots:[dbl] | P:[dbl] | The polynomial that is 0 there.
quadratic | Quadratic Equation | ax² | a:dbl, b:dbl, c:dbl | real:[dbl], imaginary:[dbl] | Both x for which a·x² + b·x + c = 0.
# Geometry
to_polar | Cartesian To Polar | r,θ | x:N, y:N | r:D, θ:D | Length and angle in radians.
from_polar | Polar To Cartesian | x,y | r:N, θ:N | x:D, y:D | From length and angle in radians.
to_sphere | Cartesian To Spherical | r,θ,φ | x:dbl, y:dbl, z:dbl | r:dbl, θ:dbl, φ:dbl | θ from the z axis, φ round it.
from_sphere | Spherical To Cartesian | x,y,z | r:dbl, θ:dbl, φ:dbl | x:dbl, y:dbl, z:dbl | θ from the z axis, φ round it.
rotate_2d | Rotate Points | ↺ | X:[dbl], Y:[dbl], degrees:dbl=90 | X turned:[dbl], Y turned:[dbl] | Round 0, 0, against the clock.
rotate_3d | Rotate Point In Space | ↺xyz | point:[dbl], x °:dbl=0, y °:dbl=0, z °:dbl=0 | turned:[dbl] | Round x, then y, then z.
distance | Distance | ↔d | a:[dbl], b:[dbl] | distance:dbl | Between two points of any dimension.
angle_between | Angle Between Vectors | ∠ | a:[dbl], b:[dbl] | degrees:dbl | From 0 to 180.
polygon | Polygon Area | ⬠ | X:[dbl], Y:[dbl] | area:dbl, perimeter:dbl, center x:dbl, center y:dbl | From its corners in order.
inside_polygon | Point In Polygon? | ⬠? | X:[dbl], Y:[dbl], x:dbl, y:dbl | inside?:bool | Whether the point lies inside.
# Array
range | Number Range | a:s:b | from:dbl=0, to:dbl=10, step:dbl=1 | numbers:[dbl] | From, to and every step between.
logspace | Logarithmic Range | 1,10,… | from:dbl=1, to:dbl=1000, points:i32=50 | numbers:[dbl] | Each one the same factor larger.
"""

def spec(text, inputs):
    out = []
    for q in filter(None, (s.strip() for s in re.split(r", (?![^{]*\})", text))):
        name, rest = q.split(":", 1) if not q.startswith("x °") else q.split(":", 1)
        m = re.fullmatch(r"(\{.*?\}|\[.*?\]+|[A-Za-z0-9]+)(?:=([^{]*))?(?:\{(.*)\})?", rest)
        d = dict(name=name, type=m[1])
        if m[2] is not None: d["default"] = {"dbl": float, "i32": int, "N": float, "bool": lambda s: s == "true"}.get(m[1], str)(m[2])
        if m[3]: d["choices"] = m[3].split(",")
        out.append(d)
    return out

def blocks():
    group, out = "", []
    for line in TEXT.strip().splitlines():
        if line.startswith("# "): group = line[2:]; continue
        q = line.split(" | ") if " | | " not in line else line.replace(" | | ", " |  | ").split(" | ")
        kind, title, symbol, ins, outs, about = q
        out.append(dict(kind=kind, title=title, group=group, symbol=symbol, **{"in": spec(ins, True), "out": spec(outs, False)}, help=about))
    return out

if __name__ == "__main__":
    new = blocks(); mine = {b["kind"] for b in new}
    old = [b for b in json.load(open(FILE)) if b["kind"] not in mine]
    assert len(mine) == len(new), "a block is there twice"
    open(FILE, "w").write("[\n" + ",\n".join(" " + json.dumps(b, ensure_ascii=False) for b in old + new) + "\n]\n")
    print(len(new), "blocks,", len(old) + len(new), "in all")
